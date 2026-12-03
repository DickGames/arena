// Load as a module before starting the exported game. The host supplies the seat.
import { connectMatch } from "/sdk/match-v1.js";
let match;
window.ArenaBridge = {
  start(receive) {
    match?.dispose();
    const emit = (type, value) => receive(JSON.stringify({ type, value }));
    match = connectMatch({
      context: window.arenaLaunch?.context,
      refreshContext: window.arenaLaunch?.refreshContext,
      onState: (view) => emit("state", view),
      onFinished: (result) => emit("finished", result),
      onStatus: (message) => emit("status", message),
    });
  },
  send(json) {
    return match?.sendInput(JSON.parse(json)) ?? false;
  },
  stop() {
    match?.dispose();
    match = undefined;
  },
};
