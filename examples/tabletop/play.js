import { connectMatch } from "/sdk/match-v1.js";
import { game, title } from "./game.js";
const $ = (id) => document.getElementById(id);
const table = $("table");
document.title = document.querySelector("h1").textContent = title;
$("hint").textContent = {
  "tic-tac-toe": "Place three marks in a line. Player 1 uses ×.",
  battleship:
    "Find three hidden boats. Each occupies one square. A red dot marks a hit.",
  cards:
    "Choose one card secretly. Higher wins a point. Each card can be played once.",
  quiz: "Five questions. Choose before the clock runs out. Each correct answer earns one point.",
}[game];
const status = (text) => ($("status").textContent = text);
const embedded =
  window.parent !== window ||
  new URLSearchParams(location.search).get("native") === "1";
let connection,
  member,
  code,
  timer,
  ended = false,
  seats = 2,
  generation = 0;
function element(tag, text, parent = table) {
  const node = document.createElement(tag);
  node.textContent = text;
  parent.append(node);
  return node;
}
function button(label, click, disabled = false, parent = table) {
  const b = element("button", label, parent);
  b.disabled = disabled;
  b.onclick = click;
  return b;
}
async function lobby(action) {
  const current = generation;
  const response = await fetch("/lobby", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ game, action, member, code, seats }),
  });
  if (!response.ok) throw Error("Lobby unavailable (" + response.status + ").");
  const data = await response.json();
  if (current !== generation) return {};
  member = data.member ?? member;
  code = data.code ?? code;
  return data;
}
async function join(action) {
  const current = generation;
  clearTimeout(timer);
  table.replaceChildren();
  status("Finding a seat…");
  try {
    const data = await lobby(action);
    if (current !== generation) return;
    if (data.context) {
      start(data.context);
      return;
    }
    if (data.status !== "waiting") throw Error("Room closed.");
    status("Waiting for another player" + (code ? " · " + code : ""));
    button("Cancel", async () => {
      clearTimeout(timer);
      await lobby("cancel").catch(() => {});
      menu();
    });
    timer = setTimeout(() => join("poll"), 1500);
  } catch (err) {
    if (current === generation) {
      menu();
      status(err.message);
    }
  }
}
let watching = false;
function menu() {
  watching = false;
  generation++;
  clearTimeout(timer);
  member = code = undefined;
  table.replaceChildren();
  status("Choose how to play");
  if (game === "quiz") {
    const label = element("label", "Players ");
    const select = element("select", "", label);
    for (let n = 2; n <= 8; n++) element("option", n, select);
    select.value = seats;
    select.onchange = () => (seats = Number(select.value));
    element("p", "");
  }
  button("Quick match", () => join("quick"));
  button("Create room", () => join("create"));
  element("p", "Have a room code?");
  const input = element("input", "");
  input.placeholder = "Room code";
  input.setAttribute("aria-label", "Room code");
  button("Join", () => {
    code = input.value.trim();
    if (code) join("join");
  });
  button("Watch", () => {
    code = input.value.trim();
    if (code) join("watch");
  });
}
function render(v) {
  if (ended) return;
  const active = v.phase === "live";
  const mine = !v.spectator && v.turn === v.seat;
  const choose = (choice) => connection.sendInput({ round: v.round, choice });
  status(
    (v.spectator ? "Watching" : "Player " + (v.seat + 1)) +
      " · " +
      (!active
        ? "Waiting for players"
        : v.turn != null
          ? mine
            ? "Your turn"
            : v.spectator
              ? "Turn · Player " + (v.turn + 1)
              : "Opponent’s turn"
          : "Round " + (v.round + 1) + " of 5"),
  );
  const focused = document.activeElement?.ariaLabel;
  table.replaceChildren();
  if (v.score) element("p", "Points · " + v.score.join(" / "));
  function grid(cells, width, labels, canPlay) {
    const g = element("section", "");
    g.style.setProperty("--columns", width);
    cells.forEach((cell, i) => {
      const label = labels(cell, i);
      const b = button(
        label,
        () => choose(i),
        !active || !canPlay || cell !== 0,
        g,
      );
      b.ariaLabel = "Square " + (i + 1) + " " + label;
    });
  }
  if (game === "tic-tac-toe") grid(v.board, 3, (c) => ["·", "×", "○"][c], mine);
  if (game === "battleship") {
    element("p", v.spectator ? "Player 2 waters" : "Opponent’s waters");
    grid(v.target, 4, (c) => ["·", "≈", "🔴"][c], mine);
    element("p", v.spectator ? "Player 1 waters" : "Your fleet");
    grid(
      v.home,
      4,
      (c, i) => (c === 2 ? "🔴" : v.fleet?.includes(i) ? "◆" : c ? "≈" : "·"),
      false,
    );
  }
  if (game === "cards") {
    if (v.last[0] != null)
      element("p", "Previous cards · " + v.last.join(" / "));
    if (v.spectator) return;
    if (v.otherReady) element("small", "Opponent has chosen.");
    element("p", v.picked != null ? "You chose " + v.picked : "Your hand");
    for (const c of v.hand)
      button(c, () => choose(c), !active || v.picked != null);
  }
  if (game === "quiz") {
    if (v.answer) element("small", "Previous answer · " + v.answer);
    if (active) {
      element("p", v.prompt + " · " + v.seconds + " s");
      v.choices.forEach((c, i) => {
        const b = button(
          (v.picked === i ? "✓ " : "") + c,
          () => choose(i),
          !!v.spectator || v.picked != null,
        );
        b.ariaLabel = c;
      });
    }
  }
  if (v.spectator && v.result) finish(v.result);
  if (focused)
    Array.from(table.querySelectorAll("button"))
      .find((b) => b.ariaLabel === focused)
      ?.focus({ preventScroll: true });
}
function finish(result) {
  if (ended) return;
  ended = true;
  status(result?.reason || "Game over");
  const winners =
    result?.winners ?? (result?.winner != null ? [result.winner] : []);
  element(
    "p",
    winners.length
      ? "Winner · " + winners.map((i) => "Player " + (i + 1)).join(", ")
      : "No winner",
  );
  if (result?.score) element("p", "Final points · " + result.score.join(" / "));
  if (result?.last) element("p", "Final cards · " + result.last.join(" / "));
  if (result?.answer) element("p", "Final answer · " + result.answer);
  for (const b of table.querySelectorAll("button")) b.disabled = true;
  if (!embedded) {
    if (!watching)
      button("Rematch", () => {
        connection.dispose();
        join("rematch");
      });
    button("New table", () => {
      connection.dispose();
      menu();
    });
  }
}
function start(context) {
  watching = !!context?.spectator;
  ended = false;
  table.replaceChildren();
  status("Connecting…");
  connection = connectMatch({
    context,
    onState: render,
    onFinished: finish,
    onStatus: status,
    refreshContext: context
      ? async () => (await lobby(watching ? "watch" : "poll")).context
      : undefined,
  });
}
$("exit").onclick = () => {
  clearTimeout(timer);
  if (embedded) connection.returnToClub();
  else {
    if (watching) connection?.dispose();
    else connection?.leave();
    if (member && !watching) lobby("cancel").catch(() => {});
    menu();
  }
};
if (embedded) start();
else menu();
