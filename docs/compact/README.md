# Proposal for game-specific Arena frames

This is a sizing experiment. Production still speaks arena.protobuf.v1 and JSON.

Run `node docs/compact/measure.mjs https://games-test.dickgames.me` with Node 24 and protoc. It opens one bot match. In one run on 2026-12-03, 100 live non-serve snapshots averaged 333 bytes as compact JS JSON, 329 with the current generic codec, 242 after removing nested type and matchId, 162 with a concrete schema preserving those fields and doubles, and 26 for the proposed motion frame. A sample move was 59, 34 and 8 bytes respectively. Proposed sizes include a one-byte kind, excluding WebSocket/TLS, admission, clock sync, round updates and recovery. The sample uses revision 1. Compare total traffic and CPU over identical replay traces before rollout.

## Ownership

Offer arena.protobuf.v2, v1 and JSON per connection. The socket binds one seat and pinned release. Negotiate schema digest at admission. If unsupported, explicitly reconnect with an available fallback before sending input. Never guess a schema from bytes. Keep lobby HTTP and existing rules ABI initially.

Arena owns kind, ordering, acknowledgement, admission, reconnect, errors and lifecycle. Use a small binary header with kind and applicable varints, then one game-defined protobuf body occupying the rest of the frame. The nested messages in pong.proto model sizing, including a length prefix. Freeze exact framing with golden vectors before implementation.

Each release declares a .proto entry, message names for input, player view, spectator view, result and optional events, plus numeric IDs for variants. Bundle a bounded descriptor set and digest with the immutable release. Generate JS/TS and Rust bindings at build time. Other engines consume the same schema. Keep game field numbers stable, reserve removed numbers and pin old matches to their original release. Validate sizes, recursion, types and seat permissions. Compute private and spectator projections before encoding. Never dispatch arbitrary uploaded codec code in the server process.

Initially map existing rule values to descriptors, cached per release, at the transport boundary. A game adapter in sandboxed rules defines units, quantization and projections. JSON and legacy Protobuf retain their existing logical views. Profile before adding a direct typed Wasm ABI. Keep generic v1 available for prototypes.

## Delivery

Send a complete baseline on join, reconnect or revision mismatch. For Pong deliver round, scores, presence and server-clock deadlines on change. Send independent motion frames with revision and tick. Acknowledge input as needed. Use quarter-unit precision only on the wire, retaining server precision. Validate ranges and contact prediction. Prefer dropping superseded unsent motion over queuing stale snapshots. Preserve ordered events and terminal results.

Use complete small turn views on changes. Represent grids with masks, cards with integer IDs and quiz text once per round. Never reveal hidden answers or hands. Avoid delta chains until measurements justify baseline tracking.

Pilot Pong behind negotiation. Test mixed formats, reconnect, spectating, protocol mismatches and cross-language fixtures. Compare bytes per match, encoding CPU, allocations, p95 input-to-display time and correction distance. Then migrate each table separately.
