# Match WebSocket transport

Offer `arena.protobuf.v1` and `arena.json.v1` on the WebSocket upgrade. Arena prefers Protobuf even if JSON appears first. Without a selected subprotocol it accepts legacy JSON. Each connection has its own encoding, including spectators and reconnects. Forward the WebSocket subprotocol header through reverse proxies.

The [browser client](../sdk/browser/match-v1.js) negotiates automatically. If opening fails, it retries without subprotocol headers for older servers. Pass `encoding: "json"` to force legacy JSON. Native Rust clients can depend on the [arena-wire crate](../sdk/wire/Cargo.toml) by pinned Git revision. Other clients can generate bindings from [arena.proto](../sdk/wire/arena.proto).

## Frames

Send exactly one Frame per binary WebSocket message or one object per JSON text message. Ping, pong and close remain standard WebSocket controls. Lobby HTTP, launch context and game rules ABI remain unchanged.

1. Send auth with ticket and protocol 2 within five seconds. The protocol number selects match semantics independently of encoding. Binary requires protocol 2.
2. Read state with matchId, tick, ack and the recipient's view. Start input sequence numbers at ack + 1. On reconnect, wait for the authoritative ack and replay outstanding commands in order. A sequence_gap error includes expectedSeq.
3. Send input with seq and game-defined payload. Reaction and signal carry emoji or signal and optional teamOnly. Arena supplies sender seat. These transient messages have no sequence number.
4. Send leave to resign. A disconnect alone allows recovery. Finished carries matchId and status. Player results can also include gameId, release, reason, result and score. Observers receive only public data.

Client frames are limited to 16 KiB. Use the schema's optional fields to distinguish an omitted value from zero or false. JSON uses lower camel case and lowercase message kinds. The WebSocket JSON format predates Protobuf and does not use ProtoJSON.

## Game values

Value encodes null, booleans, strings, finite doubles, signed negative integers, unsigned nonnegative integers, lists and string-keyed objects. Emit true for null_value. Nested values are limited to depth 24. Preserve signed 64-bit minima and unsigned 64-bit maxima. Browser decodeFrame returns bigint outside the safe Number integer range. Supply bigint for those integers when calling encodeFrame. Sequence numbers stay within the JavaScript safe range. For cross-format games, use strings for large identifiers since ordinary JSON clients can round large integers.

The [protoc fixture](../sdk/wire/state.hex) exercises integer boundaries and nested values in Rust and JavaScript. The PostgreSQL lifecycle test runs a binary seat, a JSON seat and a binary spectator together through reactions, a timed turn and completion.
