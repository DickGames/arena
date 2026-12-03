mergeInto(LibraryManager.library, {
  ArenaStart: function (namePtr) {
    var receiver = UTF8ToString(namePtr);
    window.ArenaBridge.start(function (json) {
      SendMessage(receiver, "ReceiveArena", json);
    });
  },
  ArenaSend: function (jsonPtr) {
    return window.ArenaBridge.send(UTF8ToString(jsonPtr)) ? 1 : 0;
  },
  ArenaStop: function () { window.ArenaBridge.stop(); }
});
