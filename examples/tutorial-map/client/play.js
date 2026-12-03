import { connectMatch } from "/sdk/match-v1.js";

const field = document.querySelector("#map");
const message = document.querySelector("#message");
const hint = document.querySelector("#hint");
const arrows = [...document.querySelectorAll("[data-direction]")];
const vectors = { north: [0, -1], south: [0, 1], west: [-1, 0], east: [1, 0] };
const keys = {
  ArrowUp: "north",
  ArrowDown: "south",
  ArrowLeft: "west",
  ArrowRight: "east",
  KeyW: "north",
  KeyS: "south",
  KeyA: "west",
  KeyD: "east",
};
let view;
let pending = false;
let version;
let cells = [];

function mayStep(direction) {
  if (!view || view.phase !== "live" || view.turn !== view.seat || pending)
    return false;
  const [dx, dy] = vectors[direction];
  const [x, y] = [view.position[0] + dx, view.position[1] + dy];
  return (
    x >= 0 &&
    y >= 0 &&
    x < view.map.width &&
    y < view.map.height &&
    !view.map.walls.some(([wx, wy]) => wx === x && wy === y)
  );
}
function step(direction) {
  if (!mayStep(direction)) return;
  if (bridge.sendInput({ type: "step", direction }) === false) return;
  pending = true;
  paint();
}
function directionTo(x, y) {
  return Object.keys(vectors).find(
    (d) =>
      view.position[0] + vectors[d][0] === x &&
      view.position[1] + vectors[d][1] === y,
  );
}
function paint() {
  if (!view) return;
  const { map, position, visited, phase, winner } = view;
  if (cells.length !== map.width * map.height) {
    field.replaceChildren();
    field.style.setProperty("--cols", map.width);
    field.style.setProperty("--ratio", map.width / map.height);
    cells = Array.from({ length: map.width * map.height }, (_, i) => {
      const b = document.createElement("button");
      b.type = "button";
      b.onclick = () => {
        const d = directionTo(i % map.width, Math.floor(i / map.width));
        if (d) step(d);
      };
      field.append(b);
      return b;
    });
  }
  document.querySelector("#map-name").textContent = map.title;
  cells.forEach((b, i) => {
    const x = i % map.width,
      y = Math.floor(i / map.width),
      wall = map.walls.some(([a, c]) => a === x && c === y);
    const current = position[0] === x && position[1] === y,
      seen = visited.some(([a, c]) => a === x && c === y);
    b.className = [
      "tile",
      wall ? "wall" : "",
      current ? "current" : "",
      seen ? "visited" : "",
    ]
      .filter(Boolean)
      .join(" ");
    b.setAttribute(
      "aria-label",
      `Клетка ${x + 1}, ${y + 1}${current ? ", вы здесь" : wall ? ", преграда" : seen ? ", изучена" : ""}`,
    );
    const d = directionTo(x, y);
    b.disabled = !d || !mayStep(d);
  });
  arrows.forEach((b) => {
    b.disabled = !mayStep(b.dataset.direction);
  });
  message.textContent =
    phase === "waiting"
      ? "Ждём второго игрока"
      : phase === "finished"
        ? winner === view.seat
          ? "Вы нашли маяк!"
          : winner == null
            ? "Поиск завершён"
            : "Соперник нашёл маяк"
        : view.turn === view.seat
          ? "Ваш ход"
          : "Ход соперника";
  hint.textContent =
    phase === "live"
      ? view.signal === "near"
        ? "Сильный сигнал. Маяк в двух шагах или ближе."
        : "Слабый сигнал. Исследуйте соседние клетки."
      : phase === "waiting"
        ? "Перемещайтесь по одной клетке. Победит тот, кто первым найдёт маяк."
        : "Число ходов: " + view.moves;
}
const bridge = connectMatch({
  onState(next, envelope) {
    if (!next || next.type !== "map-view") return;
    if (
      !view ||
      next.moves !== view.moves ||
      envelope?.tick !== version ||
      next.phase !== view.phase
    )
      pending = false;
    view = next;
    version = envelope?.tick;
    paint();
  },
  onStatus(status) {
    if (!view && typeof status === "string") message.textContent = status;
  },
  onFinished(result) {
    if (view?.phase === "finished") {
      paint();
      return;
    }
    if (view) {
      view = { ...view, phase: "finished", winner: result?.winner ?? null };
      paint();
    } else {
      arrows.forEach((b) => {
        b.disabled = true;
      });
    }
    if (result?.status === "aborted" || !view) {
      message.textContent = "Поиск прерван";
      hint.textContent = "Вернитесь в гостиную, чтобы начать новую партию.";
    }
  },
});
arrows.forEach((b) => {
  b.addEventListener("click", () => step(b.dataset.direction));
});
document.addEventListener("keydown", (ev) => {
  const direction = keys[ev.code];
  if (direction && !ev.repeat) {
    ev.preventDefault();
    step(direction);
  }
});
document.querySelector("#exit").onclick = () => bridge.returnToClub();
window.addEventListener("pagehide", () => bridge.dispose(), { once: true });
