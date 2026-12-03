// Drafts never leave this browser until the owner confirms the complete fleet.
const size = 8,
  count = size * size;
const labels = [
  "Море",
  "Мимо",
  "Попадание",
  "Потоплен",
  "Рядом с затонувшим кораблём",
];
const icons = [
  "",
  '<circle cx="16" cy="16" r="4"/><circle cx="16" cy="16" r="10" fill="none" stroke="currentColor" stroke-width="1.5"/>',
  '<path d="M15 2 20 10 30 7 25 16 31 23 21 22 17 31 12 23 2 26 7 17 1 10 11 11Z"/><circle cx="16" cy="16" r="4" fill="#a12d18"/>',
  '<path d="m5 8 6-3 5 7 6-7 5 4-7 8 5 6-5 4-5-7-6 6-4-5 6-6Z"/><path d="M1 29Q5 26 9 29T17 29T25 29T33 29" stroke="currentColor" fill="none"/>',
  '<circle cx="16" cy="16" r="1.8"/>',
];
function parts(ships, lengths) {
  const map = new Map();
  for (const [index, bow] of ships.entries()) {
    const vertical = bow >= count,
      len = lengths[index];
    if ((vertical ? Math.floor((bow % count) / size) : bow % size) + len > size)
      return null;
    for (let n = 0; n < len; n++) {
      const cell = (bow % count) + n * (vertical ? size : 1);
      for (const [other, part] of map)
        if (
          part.index !== index &&
          Math.abs((cell % size) - (other % size)) <= 1 &&
          Math.abs(Math.floor(cell / size) - Math.floor(other / size)) <= 1
        )
          return null;
      map.set(cell, {
        index,
        vertical,
        shape:
          len === 1
            ? "solo"
            : n === 0
              ? "bow"
              : n === len - 1
                ? "stern"
                : "middle",
      });
    }
  }
  return map;
}
export function fleetUI({ table, button, element, status, send, redraw }) {
  let draft = null,
    vertical = false,
    notice = "";
  return function draw(v) {
    const editable =
      v.placing && !v.spectator && !v.ready[v.seat] && v.phase === "live";
    const ships = draft ?? v.fleet ?? [];
    const own = parts(ships, v.lengths);
    const refresh = () => redraw(v);
    function place(i) {
      if (draft === null || draft.length >= v.lengths.length) return;
      const next = [...draft, i + (vertical ? count : 0)];
      if (parts(next, v.lengths)) {
        draft = next;
        notice = "";
      } else
        notice =
          "Здесь корабль не помещается. Оставьте просвет даже по диагонали.";
      refresh();
    }
    function board(title, rows, home) {
      const cells = rows.flatMap((row) =>
        Array.from({ length: size }, (_, x) => (row >>> (3 * x)) & 7),
      );
      const panel = element("div", "", table, "sea" + (home ? " home" : ""));
      element("p", title, panel);
      const grid = element("section", "", panel);
      grid.ariaLabel = title;
      cells.forEach((mark, i) => {
        const part = home ? own.get(i) : null;
        const play = home
          ? editable && draft !== null && draft.length < v.lengths.length
          : !v.placing &&
            !v.spectator &&
            v.phase === "live" &&
            v.turn === v.seat &&
            !mark;
        const b = button(
          "",
          () => (home ? place(i) : send({ choice: i })),
          !play,
          grid,
        );
        b.dataset.mark = mark;
        b.ariaLabel =
          "АБВГДЕЖЗ"[i % size] +
          (1 + Math.floor(i / size)) +
          " · " +
          (part && !mark ? "Корабль" : labels[mark]);
        if (part) {
          const hull = element(
            "i",
            "",
            b,
            "hull " + part.shape + (part.vertical ? " vertical" : ""),
          );
          hull.ariaHidden = "true";
        }
        if (mark)
          b.insertAdjacentHTML(
            "beforeend",
            '<svg aria-hidden="true" viewBox="0 0 32 32" fill="currentColor">' +
              icons[mark] +
              "</svg>",
          );
      });
    }
    if (v.placing) {
      status(
        v.spectator
          ? "Наблюдение · Расстановка флота"
          : editable
            ? "Расставьте флот"
            : "Ждём соперника",
      );
      if (v.spectator) return;
      if (editable) {
        const actions = element("div", "", table, "fleet-actions");
        button(
          "Перемешать",
          () => {
            draft = null;
            notice = "";
            send({ choice: 65 });
          },
          false,
          actions,
        );
        button(
          "Вручную",
          () => {
            draft = [];
            notice = "";
            refresh();
          },
          false,
          actions,
        );
        if (draft !== null) {
          button(
            "Повернуть",
            () => {
              vertical = !vertical;
              notice = "";
              refresh();
            },
            draft.length === v.lengths.length,
            actions,
          );
          button(
            "Отменить ход",
            () => {
              draft.pop();
              notice = "";
              refresh();
            },
            !draft.length,
            actions,
          );
        }
        const next = v.lengths[ships.length];
        element(
          "small",
          notice ||
            (next
              ? "Длина " +
                next +
                " · Нажмите начальную клетку. Корабль займёт клетки " +
                (vertical ? "вниз ↓" : "вправо →") +
                "."
              : "Ваш флот · " + v.lengths.join("  ·  ")),
        );
      }
      board("Ваше поле", v.home, true);
      if (editable)
        button(
          "Флот готов",
          () => send({ choice: 64, fleet: ships }),
          ships.length !== v.lengths.length,
          table,
          "primary",
        );
      element(
        "small",
        v.firstSeat === v.seat
          ? "Вы начинаете партию"
          : "Первый ход у соперника",
      );
      return;
    }
    draft = null;
    board(
      v.spectator ? "Флот второго игрока" : "Поле соперника",
      v.target,
      false,
    );
    board(v.spectator ? "Флот первого игрока" : "Ваш флот", v.home, true);
    const legend = element("div", "", table, "legend");
    for (const i of [1, 2, 3]) {
      const item = element("span", labels[i], legend);
      item.dataset.mark = i;
      item.insertAdjacentHTML(
        "afterbegin",
        '<svg aria-hidden="true" viewBox="0 0 32 32" fill="currentColor">' +
          icons[i] +
          "</svg>",
      );
    }
    element(
      "small",
      "После попадания ходите ещё раз. Точки отмечают пустые клетки вокруг потопленного корабля.",
    );
  };
}
