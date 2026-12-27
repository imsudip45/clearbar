using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;

namespace Clearbar;

/// <summary>
/// A see-through window that the graphics card shows directly. WPF's own way (AllowsTransparency) copies every
/// picture back to main memory first, which is too slow for smooth motion.
/// </summary>
internal static class Direct
{
    [StructLayout(LayoutKind.Sequential)] private struct Blur { public uint Flags; public int Enable; public IntPtr Region; public int Maximised; }
    [DllImport("dwmapi")] private static extern int DwmEnableBlurBehindWindow(IntPtr h, ref Blur b);
    [DllImport("dwmapi")] private static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n);
    [DllImport("gdi32")] private static extern IntPtr CreateRectRgn(int l, int t, int r, int b);
    [DllImport("gdi32")] private static extern bool DeleteObject(IntPtr o);
    [DllImport("user32")] private static extern bool GetWindowRect(IntPtr h, out Native.RECT r);

    private static readonly List<(Window, Func<FrameworkElement>)> All = new();

    /// <summary>Call before the window is first shown. <paramref name="outside"/> runs when the empty margin around the glass is clicked.</summary>
    public static void Make(Window w, Func<FrameworkElement> glass, Action outside)
    {
        w.WindowStyle = WindowStyle.None; w.ResizeMode = ResizeMode.NoResize; w.Background = Brushes.Transparent;
        w.SourceInitialized += (_, _) =>
        {
            var source = HwndSource.FromHwnd(new WindowInteropHelper(w).Handle)!; // the window may not be shown yet
            source.CompositionTarget.BackgroundColor = Colors.Transparent;
            // An empty region: nothing is blurred, but Windows now respects how see-through each dot is.
            var none = CreateRectRgn(0, 0, -1, -1);
            var b = new Blur { Flags = 3, Enable = 1, Region = none };
            DwmEnableBlurBehindWindow(source.Handle, ref b);
            DeleteObject(none);
            int on = 1, square = 1, noEdge = unchecked((int)0xFFFFFFFE);
            DwmSetWindowAttribute(source.Handle, 3, ref on, 4);       // no opening animation by Windows on top of ours
            DwmSetWindowAttribute(source.Handle, 33, ref square, 4);
            DwmSetWindowAttribute(source.Handle, 34, ref noEdge, 4);
            source.AddHook(Hook);
        };
        w.PreviewMouseDown += (_, e) => { if (!Over(glass(), e.GetPosition(glass()))) { e.Handled = true; outside(); } };

        All.Add((w, glass)); w.Closed += (_, _) => All.RemoveAll(a => a.Item1 == w);

        // The margin can lie over the bar or another of our windows; the mouse goes through to it there.
        IntPtr Hook(IntPtr h, int msg, IntPtr wp, IntPtr lp, ref bool handled)
        {
            if (msg != 0x84 || !w.IsVisible) return IntPtr.Zero;
            int x = (short)(lp.ToInt64() & 0xFFFF), y = (short)((lp.ToInt64() >> 16) & 0xFFFF);
            var g = glass();
            if (Over(g, g.PointFromScreen(new Point(x, y)))) return IntPtr.Zero;
            bool ours = BarWindow.Handles.Any(b => GetWindowRect(b, out var bar) && x >= bar.Left && x < bar.Right && y >= bar.Top && y < bar.Bottom);
            foreach (var (other, its) in All) ours |= other != w && other.IsVisible && Over(its(), its().PointFromScreen(new Point(x, y)));
            if (!ours) return IntPtr.Zero;
            handled = true; return new IntPtr(-1);
        }
    }

    public static bool Over(FrameworkElement g, Point p) => p.X >= 0 && p.Y >= 0 && p.X < g.ActualWidth && p.Y < g.ActualHeight;
}
