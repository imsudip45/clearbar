using System.Runtime.InteropServices;
using System.Text;

namespace Clearbar;

/// <summary>The Windows functions clearbar calls. All are ordinary, documented ones.</summary>
internal static class Native
{
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; public int Width => Right - Left; public int Height => Bottom - Top; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct SIZE { public int W, H; }
    [StructLayout(LayoutKind.Sequential)] public struct MONITORINFO { public int Size; public RECT Monitor, Work; public uint Flags; }
    [StructLayout(LayoutKind.Sequential)] public struct APPBARDATA { public int Size; public IntPtr Hwnd; public uint Callback, Edge; public RECT Rect; public IntPtr LParam; }
    [StructLayout(LayoutKind.Sequential)] public struct POWER { public byte AC, Flag, Percent, Saver; public int Life, FullLife; }
    [StructLayout(LayoutKind.Sequential)] public struct BITMAP { public int Type, Width, Height, WidthBytes; public ushort Planes, BitsPixel; public IntPtr Bits; }
    [StructLayout(LayoutKind.Sequential)] public struct BITMAPINFOHEADER { public int Size, Width, Height; public ushort Planes, BitCount; public uint Compression, SizeImage; public int X, Y; public uint Used, Important; }
    [StructLayout(LayoutKind.Sequential)] public struct DIBSECTION { public BITMAP Bm; public BITMAPINFOHEADER Bmih; public uint M0, M1, M2; public IntPtr Section; public uint Offset; }

    public delegate bool EnumProc(IntPtr h, IntPtr l);
    public delegate void WinEventProc(IntPtr hook, uint ev, IntPtr h, int obj, int child, uint thread, uint time);

    [DllImport("user32")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32")] public static extern bool EnumChildWindows(IntPtr h, EnumProc p, IntPtr l);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32")] public static extern IntPtr GetWindow(IntPtr h, uint cmd);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32", EntryPoint = "GetWindowLongPtrW")] public static extern IntPtr GetWindowLong(IntPtr h, int i);
    [DllImport("user32", EntryPoint = "SetWindowLongPtrW")] public static extern IntPtr SetWindowLong(IntPtr h, int i, IntPtr v);
    [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32")] public static extern bool ShowWindowAsync(IntPtr h, int cmd);
    [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
    [DllImport("user32")] public static extern bool RegisterHotKey(IntPtr h, int id, uint keys, uint key);
    [DllImport("user32")] public static extern bool UnregisterHotKey(IntPtr h, int id);
    [DllImport("user32")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32")] public static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32")] private static extern short GetAsyncKeyState(int key);
    [DllImport("user32")] public static extern IntPtr MonitorFromPoint(POINT p, uint f);
    [DllImport("user32")] public static extern bool GetMonitorInfo(IntPtr m, ref MONITORINFO i);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern uint RegisterWindowMessage(string s);
    [DllImport("user32")] public static extern IntPtr SetWinEventHook(uint min, uint max, IntPtr mod, WinEventProc p, uint pid, uint tid, uint f);
    [DllImport("user32")] public static extern bool UnhookWinEvent(IntPtr h);
    [DllImport("shell32")] public static extern IntPtr SHAppBarMessage(uint m, ref APPBARDATA d);
    [DllImport("dwmapi")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
    [DllImport("gdi32")] public static extern bool DeleteObject(IntPtr h);
    [DllImport("gdi32")] public static extern int GetObject(IntPtr h, int n, out DIBSECTION d);
    [DllImport("kernel32")] public static extern bool GetSystemPowerStatus(out POWER p);
    [DllImport("kernel32")] public static extern IntPtr OpenProcess(uint a, bool inherit, uint pid);
    [DllImport("kernel32")] public static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] public static extern bool QueryFullProcessImageName(IntPtr h, uint f, StringBuilder s, ref int n);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] public static extern int GetApplicationUserModelId(IntPtr h, ref int n, StringBuilder s);
    [DllImport("bthprops.cpl")] public static extern IntPtr BluetoothFindFirstRadio(ref int size, out IntPtr radio);
    [DllImport("bthprops.cpl")] public static extern bool BluetoothFindRadioClose(IntPtr h);
    [DllImport("shell32", CharSet = CharSet.Unicode, PreserveSig = false)]
    public static extern void SHCreateItemFromParsingName(string path, IntPtr ctx, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out object item);

    /// <summary>Whether a mouse button went down since the last call. The only key clearbar looks at like this is Escape, while a menu is open.</summary>
    public static bool MousePressed() { bool any = false; foreach (var b in new[] { 1, 2, 4 }) any |= GetAsyncKeyState(b) != 0; return any; }

    public static RECT PrimaryMonitor()
    {
        var info = new MONITORINFO { Size = Marshal.SizeOf<MONITORINFO>() };
        GetMonitorInfo(MonitorFromPoint(default, 1), ref info);
        return info.Monitor;
    }

    public static string Text(IntPtr h) { var s = new StringBuilder(512); GetWindowText(h, s, 512); return s.ToString(); }
    public static string Class(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }

    /// <summary>Program path and, for Store-style apps, the app id of a process.</summary>
    public static (string Path, string? AppId) Program(uint pid)
    {
        var p = OpenProcess(0x1000, false, pid);
        if (p == IntPtr.Zero) return ("", null);
        try
        {
            var path = new StringBuilder(1024); int n = 1024;
            if (!QueryFullProcessImageName(p, 0, path, ref n)) path.Clear();
            var id = new StringBuilder(256); int m = 256;
            return (path.ToString(), GetApplicationUserModelId(p, ref m, id) == 0 ? id.ToString() : null);
        }
        finally { CloseHandle(p); }
    }
}
