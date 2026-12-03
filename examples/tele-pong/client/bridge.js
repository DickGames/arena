function isMatchContext(message) {
  if (!message || typeof message !== "object") return false;
  const data = message;
  return (
    data.type === "dg:context" &&
    data.version === 1 &&
    typeof data.matchId === "string" &&
    data.matchId.length > 0 &&
    typeof data.ticket === "string" &&
    data.ticket.length > 0 &&
    (data.role === 0 || data.role === 1)
  );
}
function connectGame(onContext) {
  const hostWindow = window;
  const query = new URLSearchParams(location.search);
  const native =
    query.get("native") === "1" && window.parent === window
      ? hostWindow.webkit?.messageHandlers?.dickGames
      : void 0;
  const parentOrigin = query.get("host");
  const embedded = window.parent !== window && !!parentOrigin;
  let matchId;
  let disposed = false;
  function post(message) {
    if (disposed) return;
    if (native) native.postMessage(message);
    else if (embedded) window.parent.postMessage(message, parentOrigin);
  }
  function requestContext() {
    post({ type: "dg:ready", version: 1 });
  }
  function deliver(message) {
    if (
      disposed ||
      !isMatchContext(message) ||
      (matchId && matchId !== message.matchId)
    )
      return;
    matchId = message.matchId;
    onContext(message);
  }
  function receive(event) {
    if (
      embedded &&
      event.source === window.parent &&
      event.origin === parentOrigin
    )
      deliver(event.data);
  }
  window.addEventListener("message", receive);
  if (native) hostWindow.DickGamesHost = { deliver };
  queueMicrotask(requestContext);
  const handshake = window.setInterval(() => {
    if (!matchId) requestContext();
  }, 1200);
  return {
    hosted: !!native || embedded,
    requestContext,
    returnToClub() {
      if (matchId) post({ type: "dg:return", version: 1, matchId });
    },
    dispose() {
      disposed = true;
      clearInterval(handshake);
      window.removeEventListener("message", receive);
      if (native && hostWindow.DickGamesHost?.deliver === deliver)
        delete hostWindow.DickGamesHost;
    },
  };
}
export { connectGame, isMatchContext };
