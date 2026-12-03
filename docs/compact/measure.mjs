// Run with Node 24 and protoc. Creates one guest bot match on the supplied host.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { decodeFrame, encodeFrame } from "../../sdk/browser/match-v1.js";
const origin = new URL(process.argv[2]);
const cwd = fileURLToPath(new URL(".", import.meta.url));
function size(type, input) {
  // One extra byte for the proposed frame kind discriminator.
  return (
    1 +
    execFileSync(
      "protoc",
      ["--encode=arena.example.pong." + type, "pong.proto"],
      { cwd, input },
    ).length
  );
}
const response = await fetch(new URL("/lobby", origin), {
  method: "POST",
  headers: { "content-type": "application/json" },
  body: JSON.stringify({ game: "tele-pong", action: "bot", seats: 2 }),
});
if (!response.ok) throw Error("Lobby " + response.status);
const { context: c } = await response.json();
const ws = new WebSocket(c.wsUrl, ["arena.protobuf.v1"]);
ws.binaryType = "arraybuffer";
const rows = [];
const timeout = setTimeout(() => ws.close(), 25000);
ws.onopen = () =>
  ws.send(encodeFrame({ type: "auth", ticket: c.ticket, protocol: 2 }));
ws.onmessage = ({ data }) => {
  const m = decodeFrame(data);
  if (
    m.type !== "state" ||
    m.view.phase !== "live" ||
    m.view.serveMs ||
    rows.length >= 100
  )
    return;
  const { ball: b, paddles: p } = m.view;
  const q = (x) => Math.round(x * 4);
  const motion = ["x", "y", "vx", "vy"].map((k) => k + ":" + q(b[k])).join(" ");
  const compact = size(
    "Snapshot",
    `tick:${m.tick} ack:${m.ack} revision:1 motion { ${motion} left:${q(p[0])} right:${q(p[1])} }`,
  );
  const { matchId, type, ...view } = m.view;
  const full = size(
    "Full",
    `match_id:"${m.matchId}" tick:${m.tick} ack:${m.ack}
    view { type:"${type}" match_id:"${matchId}" phase:"live" score:[${view.score}]
    paddles:[${p}] ball { x:${b.x} y:${b.y} vx:${b.vx} vy:${b.vy} }
    remaining_ms:${view.remainingMs} serve_ms:0 online:[${view.online}] }`,
  );
  rows.push([
    Buffer.byteLength(JSON.stringify(m)),
    data.byteLength,
    encodeFrame({ ...m, view }).byteLength,
    full,
    compact,
  ]);
  if (rows.length === 100) {
    ws.send(encodeFrame({ type: "leave" }));
    ws.close();
  }
};
ws.onclose = () => {
  clearTimeout(timeout);
  if (!rows.length) throw Error("No live snapshots");
  console.log(
    "Snapshots",
    rows.length,
    "mean bytes: JSON, v1, v1 without nested type/id, typed full, proposed motion",
  );
  console.log(
    rows[0].map((_, i) => rows.reduce((s, r) => s + r[i], 0) / rows.length),
  );
  const move = { type: "input", seq: 42, payload: { type: "move", y: 270 } };
  console.log(
    "Move JSON, v1, proposed:",
    Buffer.byteLength(JSON.stringify(move)),
    encodeFrame(move).byteLength,
    size("Input", "seq:42 move { y:1080 }"),
  );
};
