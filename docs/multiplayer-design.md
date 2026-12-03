# Multiplayer architecture

Design direction. The current implementation exposes the [rules ABI](../wit/rules.wit), a [Rust rules SDK](../sdk/rust/src/lib.rs) and a [browser client](../sdk/browser/match-v1.js). The existing Engine check covers replay and interpolation. The adapters, lobby and higher-level helpers below are planned.

## Three independent contracts

1. **Rules ABI.** Arena hosts one isolated Wasm component per match. Keep initialization, advancement, per-seat views, checkpoints and restoration small. Put optional gameplay helpers above this interface.
2. **Match protocol.** A client joins a seat, sends commands and receives its view, events and results. Specify transport versions independently of each game's payload version and rules release. Document ordering, acknowledgements, reconnect, resync and terminal outcomes. Use portable values and stable IDs across languages. Keep scene graphs, graphics handles and engine object layouts local.
3. **Platform integration.** A host supplies launch context and optional identity, invitations and result delivery. Separate acquiring a seat from connecting to it. A standalone client must be able to join without an iframe or a particular social provider.

## Client engines

| Client | Planned integration |
|---|---|
| Dick Games Engine | First-party Rust adapter. Feed snapshots into simulation and interpolation. Map local input to commands. |
| Canvas, Phaser, Three.js, other Web clients | Shared JS/TS match client with callbacks independent of rendering. |
| Godot | Web bridge to JS first, then a native GDScript or C# transport if needed. |
| Unity | Web bridge to JS first, then a native C# transport if needed. |

For Engine games, share portable simulation code between the client and server rules when it builds for the rules target. Keep graphics, sound and input on the client. Verify each shared module on the actual Wasm target. A Unity or Godot client can use separately authored Wasm rules. Games requiring their own dedicated engine process can use an external server.

## Match mechanics

Support event-driven turns, fixed-step simulation and games that switch between them. Use one clock and ordered command stream. Wake idle turns on input or deadlines. Make snapshot frequency independent of simulation frequency. Preserve deadlines, state version and random generator state across recovery.

Provide opt-in helpers for turns, simultaneous choices, phases, rounds, timers, teams, scoring and reproducible randomness. Keep game-specific victory rules, bot decisions and physics in the game. Add collection helpers only after examples demonstrate reuse. Expose public, team and private views by projecting authoritative state per recipient. Spectators receive an explicit spectator view.

Begin with quick match, private rooms, invitation codes, readiness, reconnect and rematch. Match reactions and team signals are transient events with audience and lifetime. Hosts own persistent friendships, communication preferences, moderation policy and message history.

## Acceptance

Use the same rules release for an Engine client and a plain Web client in one match. Test joining, ordering, private views, disconnect, recovery, final score and rematch. Keep language-neutral fixtures for every supported protocol version. Add Unity and Godot to the supported matrix only after real exported clients pass these checks.

[External allocation and result delivery](providers.md) are optional server integrations.
