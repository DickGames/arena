import { defineGame } from "../../sdk/typescript/rules.ts";

// Take one or two stones. Whoever takes the last stone wins.
type State = { remaining: number; turn: number };
export default defineGame<State>({
  players: 2,
  initial: { remaining: 9, turn: 0 },
  view(s, seat) {
    return {
      ...s,
      seat,
      spectatorView: { remaining: s.remaining, turn: s.turn },
    };
  },
  moves(s, seat) {
    const choices: Record<string, State> = {};
    if (seat === s.turn)
      for (const n of [1, 2]) {
        if (n <= s.remaining)
          choices["take" + n] = { remaining: s.remaining - n, turn: 1 - seat };
      }
    return choices;
  },
  timeout(s) {
    return { afterMs: 30000, next: { ...s, turn: 1 - s.turn } };
  },
  result(s) {
    return s.remaining === 0
      ? { winner: 1 - s.turn, reason: "last_stone" }
      : null;
  },
});
