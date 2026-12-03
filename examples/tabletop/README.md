# Reference tables

Run `sh examples/tabletop/build.sh` from the Arena root with Node 24 and stable Rust including wasm32-wasip2. It runs native tests, builds four components and materializes a small shared browser client inside each game directory. Each game has its own rules, release and manifest.

| Directory | Mechanics |
|---|---|
| tic-tac-toe | Alternating turns, win and draw |
| battleship | Three hidden single-cell boats, seeded placement and per-seat boards |
| cards | Five simultaneous blind bids, seeded deck and scoring |
| quiz | Two to eight seats, simultaneous answers, 15-second server deadlines and tied scores |

All four checkpoint after actions. Commands carry the displayed round so a delayed input cannot play the following round. The shared session starts once every seat is present. Leaving ends the match. The quiz clock continues while a player disconnects.

Publish and activate each directory using the Arena CLI. Enable all four slugs in DG_LOBBY_GAMES and configure DG_LOBBY_ORIGIN. Serve the client from the same origin as /lobby, /ws and /sdk/match-v1.js. Open its published index.html directly or use an embedded host.

## Mixed-client acceptance

Use Node 24, Chrome and playwright-core installed in the current working directory. Build the Engine example with `cargo build --locked -p engine-core --no-default-features --example arena_table` in the Engine checkout. Run the following with absolute paths and four published release hashes in table order.

```sh
node "$ARENA/examples/tabletop/acceptance.mjs" http://127.0.0.1:56103 "$ENGINE/target/debug/examples/arena_table" "$TIC" "$FLEET" "$CARDS" "$QUIZ"
```

Omit hashes when the deployment provides /examples/<slug>/ aliases. The test creates private matches. A Rust Engine seat plays a browser seat to a verified win. Two independent Chrome contexts complete the other three games.

For read-only observers add the four slugs to DG_LOBBY_SPECTATORS. Choose Watch with the active room code. Rules project an explicit allowlist of public fields. Hidden fleets, hands and unscored choices remain private.

Set ARENA_WATCH=1 to add a third browser observer and assert public projections. CI runs scripts/check-tabletop.sh against a disposable PostgreSQL database.
