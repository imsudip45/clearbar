using System.Runtime.InteropServices;

namespace Clearbar;

/// <summary>
/// Lets the Win key open our Start instead of Windows' own, while clearbar stands in for the taskbar. Windows has no setting for
/// this, so its keyboard hook is needed. It looks at one thing only: whether Win was pressed and let go with no other key between.
/// Which other key it was is neither looked at nor kept.
/// </summary>
internal static class WinKey
{
    private delegate IntPtr Proc(int code, IntPtr w, IntPtr l);
    [StructLayout(LayoutKind.Sequential)] private struct KEY { public uint Code, Scan, Flags, Time; public IntPtr Extra; }
    [StructLayout(LayoutKind.Explicit, Size = 40)] private struct INPUT { [FieldOffset(0)] public int Type; [FieldOffset(8)] public ushort Code; [FieldOffset(12)] public uint Flags; [FieldOffset(24)] public IntPtr Extra; }
    [StructLayout(LayoutKind.Sequential)] private struct MSG { public IntPtr H; public uint M; public IntPtr W, L; public uint T; public int X, Y; }
    [DllImport("user32")] private static extern IntPtr SetWindowsHookExW(int kind, Proc p, IntPtr module, uint thread);
    [DllImport("user32")] private static extern bool UnhookWindowsHookEx(IntPtr h);
    [DllImport("user32")] private static extern IntPtr CallNextHookEx(IntPtr h, int code, IntPtr w, IntPtr l);
    [DllImport("user32")] private static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
    [DllImport("user32")] private static extern bool PostThreadMessageW(uint thread, uint m, IntPtr w, IntPtr l);
    [DllImport("user32")] private static extern uint SendInput(int n, INPUT[] i, int size);
    [DllImport("user32")] private static extern short GetAsyncKeyState(int key);
    [DllImport("kernel32")] private static extern uint GetCurrentThreadId();
    [DllImport("kernel32", CharSet = CharSet.Unicode)] private static extern IntPtr GetModuleHandleW(string? name);

    /// <summary>A key that no keyboard has. Win with it is registered as our shortcut, so Windows gives us the right to open a window.</summary>
    public const uint Signal = 0xE8;
    /// <summary>Marks keys that clearbar itself sends.</summary>
    public static readonly IntPtr Mine = new(0x636C6561);

    /// <summary>When the bar last gave a sign of life. If it hangs, the key is left to Windows.</summary>
    public static long Beat;

    private static readonly Proc Hook = OnKey; // kept, so that it isn't collected
    private static Thread? _thread; private static uint _id;

    public static void Run(bool on)
    {
        if (on == (_thread != null)) return;
        if (!on) { PostThreadMessageW(_id, 0x12, IntPtr.Zero, IntPtr.Zero); _thread = null; return; }
        using var ready = new ManualResetEventSlim();
        // A thread of its own: keys never wait for our drawing.
        _thread = new Thread(() =>
        {
            _id = GetCurrentThreadId();
            var hook = SetWindowsHookExW(13, Hook, GetModuleHandleW(null), 0);
            ready.Set();
            while (GetMessageW(out _, IntPtr.Zero, 0, 0) > 0) { }
            if (hook != IntPtr.Zero) UnhookWindowsHookEx(hook);
        }) { IsBackground = true, Name = "win key", Priority = ThreadPriority.AboveNormal };
        _thread.Start(); ready.Wait(2000);
    }

    /// <summary>Follows the keys. Only this decides, so that it can be tried out without a keyboard.</summary>
    internal struct Watcher
    {
        private bool _down, _alone;
        /// <summary>True when Win has just been let go, and nothing else was pressed along with it.</summary>
        public bool Next(bool win, bool up, bool others)
        {
            if (!win) { if (!up) _alone = false; return false; }
            if (!up) { if (!_down) (_down, _alone) = (true, !others); return false; }
            bool pressed = _down && _alone; (_down, _alone) = (false, false); return pressed;
        }
    }
    private static Watcher _watcher;

    private static IntPtr OnKey(int code, IntPtr w, IntPtr l)
    {
        if (code == 0)
        {
            var k = Marshal.PtrToStructure<KEY>(l);
            bool win = k.Code is 0x5B or 0x5C, up = (k.Flags & 0x80) != 0;
            if (k.Extra != Mine && Environment.TickCount64 - Beat < 4000 && _watcher.Next(win, up, win && !up && (Held(0x10) || Held(0x11) || Held(0x12))))
            {
                // The signal goes in while Win is still down; then Win is let go. Windows sees a shortcut, and leaves its Start closed.
                const uint release = 2, extended = 1;
                var keys = new[] { Key((ushort)Signal, 0), Key((ushort)Signal, release), Key((ushort)k.Code, release | extended) };
                if (SendInput(3, keys, Marshal.SizeOf<INPUT>()) == 3) return 1;
            }
        }
        return CallNextHookEx(IntPtr.Zero, code, w, l);
    }
    private static bool Held(int key) => GetAsyncKeyState(key) < 0;
    private static INPUT Key(ushort code, uint flags) => new() { Type = 1, Code = code, Flags = flags, Extra = Mine };
}
