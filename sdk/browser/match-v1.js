/** Browser / WKWebView SDK for a pinned multiplayer release. */
export function connectMatch({ onState, onFinished, onStatus = () => {} }) {
  const query = new URLSearchParams(location.search);
  const origin = query.get("host");
  const native =
    query.get("native") === "1" &&
    parent === window &&
    window.webkit?.messageHandlers?.dickGames;
  const embedded =
    parent !== window && origin && /^https?:$/.test(new URL(origin).protocol);
  let context,
    socket,
    timer,
    attempt = 0,
    committed = 0,
    next = 1;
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
      socket.send(JSON.stringify(value));
  }
  function finish(result) {
    if (ended) return;
    ended = true;
    pending.clear();
    onFinished?.(result);
  }
  function open() {
    if (!context || disposed || ended || socket) return;
    const url = new URL(
      "/ws/" + encodeURIComponent(context.matchId),
      location.href,
    );
    url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
    const ws = new WebSocket(url);
    socket = ws;
    synced = false;
    ws.onopen = () =>
      send({ type: "auth", ticket: context.ticket, protocol: 2 });
    ws.onmessage = (event) => {
      let message;
      try {
        message = JSON.parse(event.data);
      } catch {
        return;
      }
      if (socket !== ws || message.matchId !== context.matchId) return;
      if (message.type === "finished") {
        finish(message.result ?? message);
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
      if (event.code === 4409 || event.code === 4403) {
        onStatus("Место недоступно");
        return;
      }
      onStatus("Восстанавливаем соединение");
      later(event.code === 4401 ? () => bridge("dg:ready") : open);
    };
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
    open();
  }
  function receive(event) {
    if (embedded && event.source === parent && event.origin === origin)
      deliver(event.data);
  }
  addEventListener("message", receive);
  if (native) window.DickGamesHost = { deliver };
  const handshake = setInterval(() => {
    if (!context) bridge("dg:ready");
  }, 1000);
  queueMicrotask(() => bridge("dg:ready"));
  function dispose() {
    disposed = true;
    clearTimeout(timer);
    clearInterval(handshake);
    removeEventListener("message", receive);
    if (native && window.DickGamesHost?.deliver === deliver)
      delete window.DickGamesHost;
    socket?.close();
  }
  addEventListener("pagehide", dispose, { once: true });
  return {
    sendInput(payload) {
      if (!synced || disposed || ended || pending.size >= 32) return false;
      const seq = next++;
      pending.set(seq, payload);
      send({ type: "input", seq, payload });
      return true;
    },
    returnToClub() {
      if (!ended) send({ type: "leave" });
      bridge("dg:return");
      dispose();
    },
    dispose,
  };
}
