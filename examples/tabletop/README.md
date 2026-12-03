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

Omit hashes when the deployment provides /examples/<slug>/ aliases. The test creates private matches. A Rust Engine seat plays a browser seat twice. The host bridge translates its line-oriented JSON to binary Protobuf in one match and uses legacy JSON in the other. Chrome must negotiate Protobuf in both. Two independent Chrome contexts complete the other three games.

For read-only observers add the four slugs to DG_LOBBY_SPECTATORS. Choose Watch with the active room code. Rules project an explicit allowlist of public fields. Hidden fleets, hands and unscored choices remain private.

Set ARENA_WATCH=1 to add a third browser observer and assert public projections. CI runs scripts/check-tabletop.sh against a disposable PostgreSQL database.

## Portal and computer opponents

Set DG_LOBBY_BOTS to the comma-separated slugs that support computer opponents. Bot games always have two seats. Set ARENA_BOTS=1 and ARENA_WATCH=1 for full browser acceptance. ARENA_SHOTS can point to an existing directory for narrow-screen screenshots.

For portal packaging copy the generated client directory unchanged and inject Game SDK before play.js. Configure multiplayer origin, inviteBase, bots, spectators and maxSeats (8 for quiz, 2 otherwise). The SDK manages the lobby, transport, refresh and run lifecycle. Both direct and portal launches accept ?room=CODE. Embedded Arena hosts without Game SDK supply the match through the host bridge.
