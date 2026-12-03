# Web export bridge samples

These are integration sketches. Godot and Unity exports have not been compiled or certified. Native clients need a separate transport.

Serve the browser SDK at /sdk/match-v1.js. Before starting either player, import bridge.js as an ES module. For a standalone launch, set window.arenaLaunch to an object with context and an async refreshContext function returning the renewed context for the same seat. For embedded launch use the standard parent handshake. Keep one active bridge per page.

* Godot 4 Web: attach ArenaClient.gd to a Node. Subscribe to received before the match starts. Call send_input with a Dictionary.
* Unity Web: put Arena.jslib in Assets/Plugins/WebGL and attach ArenaClient.cs to a uniquely named active object. Subscribe to Received in Awake. Call SendInput with a JSON string.

For the tic-tac-toe example send `{"round":0,"choice":4}` to take the center on the first turn. The callback envelope contains type (state, finished, status) and value. Render the seat view from state. A false send result means the action was not queued. Use the next authoritative view to offer another action.

Before claiming support, export a real project and test two independent seats, recovery, input ordering, per-seat visibility and a full game against the reference browser client.
