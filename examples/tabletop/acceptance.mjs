import { encodeFrame, decodeFrame } from "../../sdk/browser/match-v1.js";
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
const binary = "arena.protobuf.v1";
let child, socket;
async function page(index) {
  const p = await browser.newPage({ viewport: { width: 390, height: 844 } });
  p.setDefaultTimeout(30000);
  p.on("pageerror", (e) => errors.push(e.message));
  const cdp = await p.context().newCDPSession(p);
  await cdp.send("Network.enable");
  let negotiated = false;
  cdp.on("Network.webSocketHandshakeResponseReceived", ({ response }) => {
    negotiated = Object.entries(response.headers).some(
      ([k, v]) => k.toLowerCase() === "sec-websocket-protocol" && v === binary,
    );
  });
  p.on("websocket", (ws) =>
    ws.on("framereceived", ({ payload }) => {
      if (!negotiated || !Buffer.isBuffer(payload))
        errors.push("browser did not negotiate binary Arena frames");
    }),
  );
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
      const frame = decodeFrame(payload);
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
  await viewer.getByText("Смотреть", { exact: true }).click();
  await viewer.locator("#status").filter({ hasText: "Наблюдение" }).waitFor();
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
  for (const legacy of [false, true]) {
    const p = await page(0);
    const room = await lobby({ action: "create" });
    await p.locator("input").fill(room.code);
    await p.getByText("Войти", { exact: true }).click();
    let launch;
    for (let i = 0; i < 20 && !launch; i++) {
      launch = (
        await lobby({ action: "poll", member: room.member, code: room.code })
      ).context;
      if (!launch) await new Promise((r) => setTimeout(r, 100));
    }
    assert(launch);
    socket = new WebSocket(launch.wsUrl, legacy ? [] : [binary]);
    socket.binaryType = "arraybuffer";
    child = spawn(engine, [], { stdio: ["pipe", "pipe", "inherit"] });
    const done = new Promise((resolve) => child.once("exit", resolve));
    socket.onopen = () => {
      assert.equal(socket.protocol, legacy ? "" : binary);
      child.stdin.write(JSON.stringify(launch) + "\n");
    };
    socket.onmessage = (e) =>
      child.stdin.write(
        (legacy
          ? e.data
          : JSON.stringify(decodeFrame(new Uint8Array(e.data)))) + "\n",
      );
    socket.onclose = () => child.stdin.end();
    createInterface({ input: child.stdout }).on("line", (frame) =>
      socket.send(legacy ? frame : encodeFrame(JSON.parse(frame))),
    );
    const observer = legacy ? undefined : await watch(0, room.code);
    // Wait for the authoritative opening mark before each response. A second
    // click in the same rendered round is stale on a higher-latency connection.
    for (const i of [0, 1]) {
      await p
        .locator("section button")
        .nth(i)
        .filter({ hasText: "×" })
        .waitFor();
      await p
        .locator("section button")
        .nth(i + 3)
        .click();
    }
    await p.getByText("Победа · Игрок 1").waitFor();
    assert.equal(await done, 0);
    socket.close();
    await observer?.close();
    await p.close();
    console.log(
      "Engine and browser completed tic-tac-toe",
      legacy ? "mixed JSON / protobuf" : "protobuf",
    );
  }
  for (const i of [1, 2, 3]) {
    const pages = await Promise.all([page(i), page(i)]);
    await pages[0].getByText("Создать комнату").click();
    const label = pages[0]
      .locator("#status")
      .filter({ hasText: /Ждём соперника · [A-Z0-9]+/ });
    await label.waitFor();
    const code = (await label.textContent()).split(" · ").at(-1);
    await pages[1].locator("input").fill(code);
    await pages[1].getByText("Войти", { exact: true }).click();
    await Promise.all(
      pages.map((q) =>
        q
          .locator("#status")
          .filter({ hasText: /Ваш ход|Ход соперника|Раунд 1/ })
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
                  (b) => b.textContent === "Новая игра",
                )
              )
                return true;
              if (!document.querySelector("#table button:enabled"))
                return false;
              if (!fleet)
                return document
                  .querySelector("#status")
                  .textContent.includes("Раунд " + (step + 1) + " из 5");
              return (
                [...document.querySelectorAll("section button")].filter((b) =>
                  ["≈", "×"].includes(b.textContent),
                ).length === step
              );
            },
            { fleet: i === 1, step },
            { timeout: 30000 },
          );
          if (await q.getByText("Новая игра").count()) return true;
          await q.locator("#table button:enabled").first().click();
          return false;
        }),
      );
      if (finished.some(Boolean)) break;
    }
    for (const q of pages) {
      await q.getByText("Новая игра").waitFor();
      await q.close();
    }
    await viewer?.close();
    console.log(
      ["", "battleship", "cards", "quiz"][i] + " completed in Chrome",
    );
  }
  if (process.env.ARENA_BOTS)
    for (const i of games.keys()) {
      const q = await page(i);
      await q.setViewportSize({ width: 320, height: 640 });
      await q.getByText("Играть с компьютером").click();
      let previous = null;
      for (let step = 0; step < 20; step++) {
        await q.waitForFunction(
          (prev) =>
            document.body.innerText.includes("Новая игра") ||
            (document.querySelector("#table").dataset.round !== prev &&
              document.querySelector("#table button:enabled")),
          previous,
        );
        if (await q.getByText("Новая игра").count()) break;
        assert(
          await q.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth,
          ),
        );
        if (!step && process.env.ARENA_SHOTS)
          await q.screenshot({
            path: process.env.ARENA_SHOTS + "/" + games[i] + ".png",
            fullPage: true,
          });
        previous = await q.locator("#table").getAttribute("data-round");
        await q.locator("#table button:enabled").first().click();
      }
      await q.getByText("Новая игра").click();
      await q.getByText("Играть с компьютером").waitFor();
      await q.close();
      console.log(games[i] + " completed against bot");
    }
  assert.deepEqual(errors, []);
} finally {
  socket?.close();
  child?.kill();
  await browser.close();
}
