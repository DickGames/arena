extends Node

signal received(kind: String, value: Variant)
var bridge: JavaScriptObject
# Keep the callback alive until the exported scene exits.
var callback: JavaScriptObject

func _ready() -> void:
    if not OS.has_feature("web"):
        return
    bridge = JavaScriptBridge.get_interface("ArenaBridge")
    callback = JavaScriptBridge.create_callback(_receive)
    bridge.start(callback)

func _receive(args: Array) -> void:
    var message = JSON.parse_string(args[0])
    received.emit(message.type, message.value)

func send_input(command: Dictionary) -> bool:
    return bridge != null and bridge.send(JSON.stringify(command))

func _exit_tree() -> void:
    if bridge != null:
        bridge.stop()
