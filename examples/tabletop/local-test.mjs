import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { rulesInstance } from "../../sdk/browser/local.js";
for (const slug of ["tic-tac-toe", "battleship", "cards", "quiz"]) {
  const bytes = await readFile(
    new URL("../" + slug + "/client/rules.wasm", import.meta.url),
  );
  const rules = rulesInstance((await WebAssembly.instantiate(bytes)).instance);
  const config = {
    matchId: "test",
    players: 2,
    seed: 42,
    config: { botSeat: 1, firstSeat: 1 },
  };
  assert.throws(() => rules.init({ ...config, players: 1 }));
  rules.init(config);
  const online = [0, 1].map((seat) => ({
    type: "presence",
    seat,
    online: true,
  }));
  assert.equal(rules.advance(0, 0, online), null);
  const view = rules.view(0);
  assert.equal(view.phase, "live");
  assert.equal(view.seat, 0);
  assert.equal(view.botSeat, 1);
  assert.equal(
    rules.advance(17, 0, [{ type: "leave", seat: 0 }]).reason,
    "left",
  );
  console.log(slug, "local ABI passed");
}
