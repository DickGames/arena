using System;
using System.Runtime.InteropServices;
using UnityEngine;
using UnityEngine.Scripting;

public sealed class ArenaClient : MonoBehaviour {
    public event Action<string> Received;

    [Preserve]
    public void ReceiveArena(string json) => Received?.Invoke(json);

#if UNITY_WEBGL && !UNITY_EDITOR
    [DllImport("__Internal")] static extern void ArenaStart(string name);
    [DllImport("__Internal")] static extern int ArenaSend(string json);
    [DllImport("__Internal")] static extern void ArenaStop();
    void Start() => ArenaStart(gameObject.name);
    void OnDestroy() => ArenaStop();
    public bool SendInput(string json) => ArenaSend(json) != 0;
#else
    public bool SendInput(string json) => false;
#endif
}
