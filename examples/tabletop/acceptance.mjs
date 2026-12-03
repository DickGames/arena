import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
const { chromium } = createRequire(process.cwd() + "/package.json")(
  "playwright-core",
);
const [origin, engine, ...releases] = process.argv.slice(2);
const games = ["tic-tac-toe", "battleship", "cards", "quiz"];
assert(
  ["localhost", "127.0.0.1"].includes(new URL(origin).hostname) ||
    origin === "https://games-test.dickgames.me",
);
assert([0, 4].includes(releases.length));
const browser = await chromium.launch({ channel: "chrome" });
const errors = [];
let child, socket;
async function page(index) {
  const p = await browser.newPage({ viewport: { width: 390, height: 844 } });
  p.setDefaultTimeout(30000);
  p.on("pageerror", (e) => errors.push(e.message));
  await p.goto(
    origin +
      (releases.length
        ? "/releases/" + releases[index] + "/index.html"
        : "/examples/" + games[index] + "/"),
  );
  return p;
}
async function watch(index, code) {
  if (!process.env.ARENA_WATCH) return;
  const viewer = await page(index);
  viewer.on("websocket", (ws) =>
    ws.on("framereceived", ({ payload }) => {
      const frame = JSON.parse(payload.toString());
      if (frame.type !== "state") return;
      if (
        !frame.view.spectator ||
        ["seat", "fleet", "hand", "picked", "otherReady", "answers"].some(
          (key) => key in frame.view,
        )
      )
        errors.push("unexpected spectator projection");
    }),
  );
  await viewer.locator("input").fill(code);
  await viewer.getByText("Watch", { exact: true }).click();
  await viewer.locator("#status").filter({ hasText: "Watching" }).waitFor();
  assert.equal(await viewer.locator("#table button:enabled").count(), 0);
  return viewer;
}
async function lobby(data) {
  const r = await fetch(origin + "/lobby", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ game: "tic-tac-toe", ...data }),
  });
  assert.equal(r.status, 200);
  return r.json();
}
try {
  const p = await page(0);
  const room = await lobby({ action: "create" });
  await p.locator("input").fill(room.code);
  await p.getByText("Join", { exact: true }).click();
  let launch;
  for (let i = 0; i < 20 && !launch; i++) {
    launch = (
      await lobby({ action: "poll", member: room.member, code: room.code })
    ).context;
    if (!launch) await new Promise((r) => setTimeout(r, 100));
  }
  assert(launch);
  socket = new WebSocket(launch.wsUrl);
  child = spawn(engine, [], { stdio: ["pipe", "pipe", "inherit"] });
  const done = new Promise((resolve) => child.once("exit", resolve));
  socket.onopen = () => child.stdin.write(JSON.stringify(launch) + "\n");
  socket.onmessage = (e) => child.stdin.write(e.data + "\n");
  socket.onclose = () => child.stdin.end();
  createInterface({ input: child.stdout }).on("line", (frame) =>
    socket.send(frame),
  );
  const observer = await watch(0, room.code);
  // Wait for the authoritative opening mark before each response. A second
  // click in the same rendered round is stale on a higher-latency connection.
  for (const i of [0, 1]) {
    await p.locator("section button").nth(i).filter({ hasText: "×" }).waitFor();
    await p
      .locator("section button")
      .nth(i + 3)
      .click();
  }
  await p.getByText("Winner · Player 1").waitFor();
  assert.equal(await done, 0);
  socket.close();
  await observer?.close();
  await p.close();
  console.log("Engine and browser completed tic-tac-toe");
  for (const i of [1, 2, 3]) {
    const pages = await Promise.all([page(i), page(i)]);
    await pages[0].getByText("Create room").click();
    const label = pages[0]
      .locator("#status")
      .filter({ hasText: /Waiting for another player · [A-Z0-9]+/ });
    await label.waitFor();
    const code = (await label.textContent()).split(" · ").at(-1);
    await pages[1].locator("input").fill(code);
    await pages[1].getByText("Join", { exact: true }).click();
    await Promise.all(
      pages.map((q) =>
        q
          .locator("#status")
          .filter({ hasText: /Your turn|Opponent’s turn|Round 1/ })
          .waitFor(),
      ),
    );
    const viewer = await watch(i, code);
    // Never reuse a previous round's enabled button. Wait for the next
    // authoritative render or the terminal menu on each participating seat.
    for (let step = 0; step < (i === 1 ? 32 : 5); step++) {
      const actors = i === 1 ? [pages[step % 2]] : pages;
      const finished = await Promise.all(
        actors.map(async (q) => {
          await q.waitForFunction(
            ({ fleet, step }) => {
              if (
                [...document.querySelectorAll("#table button")].some(
                  (b) => b.textContent === "New table",
                )
              )
                return true;
              if (!document.querySelector("#table button:enabled"))
                return false;
              if (!fleet)
                return document
                  .querySelector("#status")
                  .textContent.includes("Round " + (step + 1) + " of 5");
              return (
                [...document.querySelectorAll("section button")].filter((b) =>
                  ["≈", "🔴"].includes(b.textContent),
                ).length === step
              );
            },
            { fleet: i === 1, step },
            { timeout: 30000 },
          );
          if (await q.getByText("New table").count()) return true;
          await q.locator("#table button:enabled").first().click();
          return false;
        }),
      );
      if (finished.some(Boolean)) break;
    }
    for (const q of pages) {
      await q.getByText("New table").waitFor();
      await q.close();
    }
    await viewer?.close();
    console.log(
      ["", "battleship", "cards", "quiz"][i] + " completed in Chrome",
    );
  }
  assert.deepEqual(errors, []);
} finally {
  socket?.close();
  child?.kill();
  await browser.close();
}
