using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;

namespace Clearbar;

/// <summary>Where a panel belongs: above or below this island, on this screen.</summary>
/// <param name="Island">In units of 1/96 inch at the scale of that screen.</param>
/// <param name="Screen">In pixels.</param>
/// <param name="Below">It hangs at the top of the screen, and panels open below it.</param>
public readonly record struct Spot(Rect Island, Native.RECT Screen, bool Below = false);

/// <summary>The screens that are connected. Each can have a scale of its own.</summary>
internal static class Screens
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] private struct INFO { public int Size; public Native.RECT Monitor, Work; public uint Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; }
    private delegate bool Proc(IntPtr monitor, IntPtr dc, IntPtr rect, IntPtr l);
    [DllImport("user32")] private static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, Proc p, IntPtr l);
    [DllImport("user32", EntryPoint = "GetMonitorInfoW", CharSet = CharSet.Unicode)] private static extern bool GetInfo(IntPtr m, ref INFO i);
    [DllImport("user32")] private static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
    [DllImport("user32")] private static extern bool GetWindowRect(IntPtr h, out Native.RECT r);
    [DllImport("shcore")] private static extern int GetDpiForMonitor(IntPtr m, int kind, out uint x, out uint y);

    private static INFO Info(IntPtr m) { var i = new INFO { Size = Marshal.SizeOf<INFO>(), Name = "" }; GetInfo(m, ref i); return i; }

    public static List<(string Name, Native.RECT Place, bool First)> All()
    {
        var all = new List<(string, Native.RECT, bool)>();
        EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (m, _, _, _) => { var i = Info(m); if (i.Monitor.Width > 0) all.Add((i.Name, i.Monitor, (i.Flags & 1) != 0)); return true; }, IntPtr.Zero);
        return all;
    }

    /// <summary>The screen a point in pixels lies on, or the nearest one.</summary>
    public static Native.RECT At(Point p) => Info(Native.MonitorFromPoint(new Native.POINT { X = (int)p.X, Y = (int)p.Y }, 2)).Monitor;
    public static Native.RECT Of(IntPtr window) => Info(MonitorFromWindow(window, 2)).Monitor;
    /// <summary>The part of a screen that windows may use.</summary>
    public static Native.RECT Work(Native.RECT screen) => Info(Native.MonitorFromPoint(new Native.POINT { X = screen.Left + 1, Y = screen.Top + 1 }, 2)).Work;
    [DllImport("user32")] private static extern bool IsZoomed(IntPtr h);
    [DllImport("user32")] private static extern int GetWindowLongW(IntPtr h, int what);
    public static bool Same(Native.RECT a, Native.RECT b) => a.Left == b.Left && a.Top == b.Top && a.Right == b.Right && a.Bottom == b.Bottom;

    /// <summary>Whether it is full screen. A maximised window with a title or a frame is not, even where it may use the whole screen.</summary>
    public static bool Fills(IntPtr window, Native.RECT screen) => !(IsZoomed(window) && (GetWindowLongW(window, -16) & 0xC40000) != 0) && GetWindowRect(window, out var r) && r.Left <= screen.Left && r.Top <= screen.Top && r.Right >= screen.Right && r.Bottom >= screen.Bottom;

    /// <summary>
    /// Moves a window that is still out of sight to a screen, so that it takes on the scale there before it is laid out and placed.
    /// Gives that scale.
    /// </summary>
    public static DpiScale Bring(Window w, Native.RECT screen)
    {
        var h = new WindowInteropHelper(w).EnsureHandle();
        const uint noSize = 1, noOrder = 4, noActivation = 0x10;
        GetWindowRect(h, out var r); int x = (r.Left + r.Right) / 2, y = (r.Top + r.Bottom) / 2; // by its middle: the room for the shadow may reach over the edge
        bool there = x >= screen.Left && x < screen.Right && y >= screen.Top && y < screen.Bottom;
        if (!there) Native.SetWindowPos(h, IntPtr.Zero, screen.Left + (screen.Width - r.Width) / 2, screen.Top + Math.Max(0, (screen.Height - r.Height) / 2), 0, 0, noSize | noOrder | noActivation);
        GetDpiForMonitor(Native.MonitorFromPoint(new Native.POINT { X = screen.Left + 1, Y = screen.Top + 1 }, 2), 0, out var dpi, out _);
        if (dpi > 0 && !w.IsVisible && Math.Abs(VisualTreeHelper.GetDpi(w).PixelsPerInchX - dpi) > 0.5) w.Show(); // some only hear of the new scale once they are shown
        return VisualTreeHelper.GetDpi(w);
    }
}
