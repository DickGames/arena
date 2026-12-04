// Regenerate the compatibility samples from a checkout of mauri-labs/universe at c7ef478 (legacy physics).
// node tests/fixtures/pong-reference.mjs /path/to/universe > tests/fixtures/pong-trace.json
import { createRequire } from "node:module";
import path from "node:path";
const root = path.resolve(process.argv[2], "club/game");
const require = createRequire(path.join(root, "package.json"));
const { outputFiles } = await require("esbuild").build({
  entryPoints: [path.join(root, "server/physics.ts")],
  bundle: true,
  platform: "node",
  format: "esm",
  write: false,
});
const { Match } = await import(
  "data:text/javascript;base64," +
    Buffer.from(outputFiles[0].contents).toString("base64")
);
const match = new Match("golden", 1000);
match.online = [true, true];
match.begin(1000);
const dtUs = 16667;
const samples = [];
for (let frame = 1; frame <= 1800; frame++) {
  const now = 1000 + Math.floor((frame * dtUs) / 1000);
  if (frame === 15) match.input(0, -200);
  if (frame === 16) match.input(1, 411);
  if (frame === 290) match.input(1, 999);
  match.step(dtUs / 1e6, now);
  if (
    frame % 60 === 0 ||
    [15, 16, 182, 200, 290].includes(frame) ||
    match.phase === "finished"
  ) {
    const { score, ball, paddles, phase, reason, remainingMs, serveMs } =
      match.snapshot(now);
    samples.push({
      frame,
      score,
      ball,
      paddles,
      phase,
      reason,
      remainingMs,
      serveMs,
    });
  }
  if (match.phase === "finished") break;
}
console.log(JSON.stringify(samples, null, 2));
