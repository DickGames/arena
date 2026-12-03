/** Browser / WKWebView SDK for a pinned multiplayer release. */
export function connectMatch({
  encoding = "auto",
  context: initial,
  refreshContext,
  onContext,
  onReaction,
  onSignal,
  onState,
  onFinished,
  onStatus = () => {},
}) {
  const query = new URLSearchParams(initial ? "" : location.search);
  const origin = query.get("host");
  const native =
    query.get("native") === "1" &&
    parent === window &&
    window.webkit?.messageHandlers?.dickGames;
  const embedded =
    !initial &&
    parent !== window &&
    origin &&
    /^https?:$/.test(new URL(origin).protocol);
  let context = initial,
    socket,
    timer,
    attempt = 0,
    committed = 0,
    next = 1;
  let legacyJson = encoding === "json";
  let synced = false,
    disposed = false,
    ended = false;
  const pending = new Map();
  function bridge(type) {
    const message = { type, version: 1 };
    if (context) message.matchId = context.matchId;
    if (native) native.postMessage(message);
    else if (embedded) parent.postMessage(message, origin);
  }
  function later(fn) {
    clearTimeout(timer);
    timer = setTimeout(fn, Math.min(5000, 350 * 2 ** Math.min(attempt++, 4)));
  }
  function send(value) {
    if (socket?.readyState === WebSocket.OPEN)
      socket.send(
        socket.protocol === PROTOBUF
          ? encodeFrame(value)
          : JSON.stringify(value),
      );
  }
  function finish(result, message) {
    if (ended) return;
    ended = true;
    pending.clear();
    onFinished?.(result, message);
  }
  function open() {
    if (!context || disposed || ended || socket) return;
    const url = context.wsUrl
      ? new URL(context.wsUrl)
      : new URL("/ws/" + encodeURIComponent(context.matchId), location.href);
    if (url.protocol === "https:") url.protocol = "wss:";
    if (url.protocol === "http:") url.protocol = "ws:";
    const ws = legacyJson
      ? new WebSocket(url)
      : new WebSocket(url, [PROTOBUF, JSON_PROTOCOL]);
    ws.binaryType = "arraybuffer";
    let opened = false;
    socket = ws;
    synced = false;
    ws.onopen = () => {
      opened = true;
      send({ type: "auth", ticket: context.ticket, protocol: 2 });
    };
    ws.onmessage = (event) => {
      let message;
      try {
        message =
          ws.protocol === PROTOBUF
            ? decodeFrame(event.data)
            : JSON.parse(event.data);
      } catch {
        return;
      }
      if (socket !== ws || message.matchId !== context.matchId) return;
      if (message.type === "signal") return onSignal?.(message);
      if (message.type === "reaction") return onReaction?.(message);
      if (message.type === "finished") {
        finish(message.result ?? message, message);
        return;
      }
      if (message.type !== "state" && message.type !== "ack") return;
      if (Number.isSafeInteger(message.ack)) {
        committed = Math.max(committed, message.ack);
        next = Math.max(next, committed + 1);
        for (const seq of pending.keys())
          if (seq <= committed) pending.delete(seq);
      }
      if (!synced) {
        synced = true;
        attempt = 0;
        for (const [seq, payload] of pending)
          send({ type: "input", seq, payload });
      }
      if (message.type === "state") {
        const view = message.view ?? message;
        onState?.(view, message);
        if (view.phase === "finished" && !message.view) finish(view);
      }
    };
    ws.onclose = (event) => {
      if (socket !== ws) return;
      socket = undefined;
      synced = false;
      if (disposed || ended) return;
      if (!opened && !legacyJson) {
        legacyJson = true;
        later(open);
        return;
      }
      if (event.code === 4409 || event.code === 4403) {
        onStatus("Место недоступно");
        return;
      }
      onStatus("Восстанавливаем соединение");
      if (event.code !== 4401) later(open);
      else if (refreshContext) later(renew);
      else if (!initial) later(() => bridge("dg:ready"));
      else onStatus("Match access expired");
    };
  }
  async function renew() {
    if (disposed || ended) return;
    try {
      const next = await refreshContext();
      if (
        next?.matchId !== context.matchId ||
        next.role !== context.role ||
        !next.ticket
      )
        throw Error("Invalid refreshed seat");
      context = next;
      open();
    } catch {
      if (!disposed && !ended) later(renew);
    }
  }
  function deliver(message) {
    if (
      disposed ||
      message?.type !== "dg:context" ||
      message.version !== 1 ||
      !message.ticket ||
      !message.matchId ||
      (context && context.matchId !== message.matchId)
    )
      return;
    context = message;
    onContext?.(context);
    open();
  }
  function receive(event) {
    if (embedded && event.source === parent && event.origin === origin)
      deliver(event.data);
  }
  if (!initial) addEventListener("message", receive);
  if (native) window.DickGamesHost = { deliver };
  const handshake = initial
    ? null
    : setInterval(() => {
        if (!context) bridge("dg:ready");
      }, 1000);
  queueMicrotask(
    initial
      ? () => {
          if (!disposed) {
            onContext?.(initial);
            open();
          }
        }
      : () => bridge("dg:ready"),
  );
  function dispose() {
    disposed = true;
    clearTimeout(timer);
    clearInterval(handshake);
    if (!initial) removeEventListener("message", receive);
    globalThis.removeEventListener?.("pagehide", dispose);
    if (native && window.DickGamesHost?.deliver === deliver)
      delete window.DickGamesHost;
    socket?.close();
  }
  globalThis.addEventListener?.("pagehide", dispose, { once: true });
  return {
    signal(signal, teamOnly = false) {
      if (!synced || disposed || ended || context.spectator) return false;
      send({ type: "signal", signal, teamOnly });
      return true;
    },
    react(emoji, teamOnly = false) {
      if (!synced || disposed || ended || context.spectator) return false;
      send({ type: "reaction", emoji, teamOnly });
      return true;
    },
    sendInput(payload) {
      if (context?.spectator) return false;
      if (!synced || disposed || ended || pending.size >= 32) return false;
      const seq = next++;
      pending.set(seq, payload);
      send({ type: "input", seq, payload });
      return true;
    },
    leave() {
      if (!ended) send({ type: "leave" });
      dispose();
    },
    returnToClub() {
      if (!ended) send({ type: "leave" });
      bridge("dg:return");
      dispose();
    },
    dispose,
  };
}

// Standalone browser codec for sdk/wire/arena.proto. Keep this module self-contained
// so games can vendor the same file served by Arena without a bundler.
export const PROTOBUF = "arena.protobuf.v1",
  JSON_PROTOCOL = "arena.json.v1";
const kinds = [
  "",
  "auth",
  "input",
  "leave",
  "state",
  "ack",
  "finished",
  "error",
  "signal",
  "reaction",
];
const fields = [
  "",
  "type",
  "matchId",
  "ticket",
  "protocol",
  "seq",
  "payload",
  "tick",
  "ack",
  "view",
  "result",
  "status",
  "reason",
  "gameId",
  "release",
  "score",
  "code",
  "expectedSeq",
  "seat",
  "teamOnly",
  "signal",
  "emoji",
];
const integers = new Set([1, 4, 5, 7, 8, 17, 18, 19]),
  dynamic = new Set([6, 9, 10, 15]);
const utf8 = new TextEncoder(),
  text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
function check(ok) {
  if (!ok) throw TypeError("Invalid Arena protobuf frame");
}
function compact(n) {
  return n >= BigInt(Number.MIN_SAFE_INTEGER) &&
    n <= BigInt(Number.MAX_SAFE_INTEGER)
    ? Number(n)
    : n;
}
function uint(out, n) {
  check(typeof n === "bigint" || Number.isSafeInteger(n));
  n = BigInt(n);
  check(n >= 0n && n <= 0xffffffffffffffffn);
  while (n >= 128n) {
    out.push(Number(n & 127n) | 128);
    n >>= 7n;
  }
  out.push(Number(n));
}
function field(out, id, wire, value) {
  uint(out, id * 8 + wire);
  if (wire === 0) return uint(out, value);
  if (wire === 2) uint(out, value.length);
  for (const b of value) out.push(b);
}
function encodeValue(v, d = 0) {
  check(d <= 24);
  const out = [];
  if (v === null) field(out, 1, 0, 1);
  else if (typeof v === "boolean") field(out, 2, 0, +v);
  else if (typeof v === "bigint" || Number.isInteger(v)) {
    check(typeof v === "bigint" || Number.isSafeInteger(v));
    if (v < 0) field(out, 3, 0, -2n * BigInt(v) - 1n);
    else field(out, 4, 0, v);
  } else if (typeof v === "number") {
    check(Number.isFinite(v));
    const bytes = new Uint8Array(8);
    new DataView(bytes.buffer).setFloat64(0, v, true);
    field(out, 5, 1, bytes);
  } else if (typeof v === "string") field(out, 6, 2, utf8.encode(v));
  else if (Array.isArray(v)) {
    const list = [];
    for (const x of v) field(list, 1, 2, encodeValue(x, d + 1));
    field(out, 7, 2, list);
  } else {
    check(typeof v === "object");
    const map = [];
    for (const [k, x] of Object.entries(v)) {
      if (x === undefined) continue;
      const entry = [];
      field(entry, 1, 2, utf8.encode(k));
      field(entry, 2, 2, encodeValue(x, d + 1));
      field(map, 1, 2, entry);
    }
    field(out, 8, 2, map);
  }
  return out;
}
export function encodeFrame(frame) {
  const out = [],
    kind = kinds.indexOf(frame.type);
  check(kind > 0);
  field(out, 1, 0, kind);
  for (let i = 2; i < fields.length; i++) {
    const v = frame[fields[i]];
    if (v === undefined) continue;
    if (integers.has(i)) field(out, i, 0, i === 19 ? +v : v);
    else field(out, i, 2, dynamic.has(i) ? encodeValue(v) : utf8.encode(v));
  }
  return Uint8Array.from(out);
}
function* entries(bytes) {
  let at = 0;
  function read() {
    let n = 0n;
    for (let shift = 0n; shift < 70n; shift += 7n) {
      check(at < bytes.length);
      const b = bytes[at++];
      n |= BigInt(b & 127) << shift;
      if (b < 128) {
        check(n <= 0xffffffffffffffffn);
        return n;
      }
    }
    throw TypeError("Invalid varint");
  }
  while (at < bytes.length) {
    const tag = Number(read()),
      id = Math.floor(tag / 8),
      wire = tag % 8;
    check(id > 0 && id < 536870912);
    if (wire === 0) {
      yield [id, wire, read()];
      continue;
    }
    const size =
      wire === 1 ? 8 : wire === 5 ? 4 : wire === 2 ? Number(read()) : -1;
    check(size >= 0 && size <= bytes.length - at);
    const data = bytes.subarray(at, at + size);
    at += size;
    yield [id, wire, data];
  }
}
function decodeValue(bytes, d = 0) {
  check(d <= 24);
  let v;
  for (const [i, w, x] of entries(bytes)) {
    if (i > 8) continue;
    check(w === (i <= 4 ? 0 : i === 5 ? 1 : 2));
    if (i === 1) v = null;
    if (i === 2) v = x !== 0n;
    if (i === 3) v = compact((x >> 1n) ^ -(x & 1n));
    if (i === 4) v = compact(x);
    if (i === 5) {
      v = new DataView(x.buffer, x.byteOffset, 8).getFloat64(0, true);
      check(Number.isFinite(v));
    }
    if (i === 6) v = text.decode(x);
    if (i === 7 || i === 8) {
      const items = [];
      for (const [j, t, b] of entries(x)) {
        if (j !== 1) continue;
        check(t === 2);
        if (i === 7) {
          items.push(decodeValue(b, d + 1));
          continue;
        }
        let key = "",
          value;
        for (const [k, u, z] of entries(b)) {
          if (k === 1) {
            check(u === 2);
            key = text.decode(z);
          }
          if (k === 2) {
            check(u === 2);
            value = decodeValue(z, d + 1);
          }
        }
        check(value !== undefined);
        items.push([key, value]);
      }
      v = i === 7 ? items : Object.fromEntries(items);
    }
  }
  check(v !== undefined);
  return v;
}
export function decodeFrame(input) {
  const frame = {};
  for (const [i, w, x] of entries(new Uint8Array(input))) {
    if (i >= fields.length) continue;
    check(w === (integers.has(i) ? 0 : 2));
    frame[fields[i]] =
      w === 0
        ? i === 1
          ? kinds[Number(x)]
          : i === 19
            ? x !== 0n
            : compact(x)
        : dynamic.has(i)
          ? decodeValue(x)
          : text.decode(x);
  }
  check(frame.type);
  return frame;
}
