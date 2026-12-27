using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Media;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>
/// The room that windows may use. The hidden taskbar of Windows still keeps its strip free; with a bar that hides or floats over them, windows get that too.
/// This lasts until Windows counts again, and is not a setting of Windows.
/// </summary>
internal static class WorkArea
{
    [DllImport("user32", EntryPoint = "SystemParametersInfoW")] private static extern bool Set(uint what, uint a, ref Native.RECT r, uint tell);
    [DllImport("user32")] private static extern bool GetWindowRect(IntPtr h, out Native.RECT r);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern IntPtr CreateWindowExW(uint ex, string cls, string name, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr p);
    [DllImport("user32")] private static extern bool DestroyWindow(IntPtr h);

    /// <summary>Gives the strip of the hidden taskbar on this screen to the windows. Leaves the room of other programs' bars alone.</summary>
    public static void Open(Native.RECT screen)
    {
        var work = Screens.Work(screen); if (work.Bottom >= screen.Bottom) return;
        foreach (var bar in Taskbar.Everyone())
            if (GetWindowRect(bar, out var r) && r.Bottom == screen.Bottom && r.Left == screen.Left && Math.Abs(work.Bottom - r.Top) <= 3) { work.Bottom = screen.Bottom; Set(0x2F, 0, ref work, 2); return; }
    }

    private delegate bool Each(IntPtr h, IntPtr l);
    [DllImport("user32")] private static extern bool EnumWindows(Each e, IntPtr l);
    [DllImport("user32")] private static extern bool IsZoomed(IntPtr h);
    private static readonly Dictionary<IntPtr, int> Tried = new();
    /// <summary>Windows that are maximised already do not follow by themselves when the room grows. A window that refuses is left alone.</summary>
    public static void Stretch(Native.RECT screen)
    {
        if (Screens.Work(screen).Bottom < screen.Bottom) return;
        EnumWindows((h, _) =>
        {
            if (!IsZoomed(h) || !Native.IsWindowVisible(h) || !GetWindowRect(h, out var r) || !Screens.Same(Screens.Of(h), screen)) return true;
            int lack = screen.Bottom - r.Bottom, tries = Tried.GetValueOrDefault(h); if (lack <= 0 || lack > 260) { Tried.Remove(h); return true; }
            if (tries >= 3) return true;
            Tried[h] = tries + 1; Native.SetWindowPos(h, IntPtr.Zero, r.Left, r.Top, r.Width, r.Height + lack + Math.Max(0, screen.Left - r.Left), 0x4014);
            return true;
        }, IntPtr.Zero);
    }

    /// <summary>Lets Windows count again. It does so whenever a program takes a strip at an edge and gives it back.</summary>
    public static void Recount()
    {
        foreach (var (_, screen, _) in Screens.All())
        {
            if (Screens.Work(screen).Bottom < screen.Bottom) continue;
            var h = CreateWindowExW(0x08000080, "Static", "", 0x80000000, screen.Left, screen.Bottom - 1, 1, 1, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); if (h == IntPtr.Zero) continue;
            var d = new Native.APPBARDATA { Size = Marshal.SizeOf<Native.APPBARDATA>(), Hwnd = h, Edge = 3 };
            Native.SHAppBarMessage(0, ref d); d.Rect = screen; d.Rect.Top = d.Rect.Bottom - 1; Native.SHAppBarMessage(2, ref d); d.Rect.Top = d.Rect.Bottom - 1; Native.SHAppBarMessage(3, ref d); Native.SHAppBarMessage(1, ref d);
            DestroyWindow(h);
        }
    }
}

/// <summary>A bar that slides away when it is not needed, and comes back when the pointer touches the lower edge of its screen.</summary>
public partial class BarWindow
{
    private readonly DispatcherTimer _edge = new(DispatcherPriority.Input) { Interval = TimeSpan.FromMilliseconds(50) };
    private readonly TranslateTransform _slide = new();
    private bool _away, _moving, _hides; private long _leftAt, _touchedAt, _began; private double _from, _fadeFrom;

    /// <summary>How far it goes: all of it, below the edge.</summary>
    private double Depth => BarHeight;

    private void SetUpHiding() { Islands.RenderTransform = _slide; _edge.Tick += (_, _) => WatchEdge(); }

    /// <summary>Whether windows may use the place of the bar as well.</summary>
    private static bool GivesRoom => Theme.Now.AutoHide || Theme.Now.Floats;

    /// <summary>Opens the room on every screen where it is not wanted for a bar.</summary>
    private void OpenRoom()
    {
        if (!Taskbar.Replaced) return;
        foreach (var (_, screen, _) in Screens.All()) if (GivesRoom || !All.Any(b => Screens.Same(b._screen, screen))) { WorkArea.Open(screen); WorkArea.Stretch(screen); }
    }

    /// <summary>Makes the bar agree with the switches.</summary>
    private void SetHiding()
    {
        bool hides = Theme.Now.AutoHide;
        if (hides != _hides)
        {
            _hides = hides; _leftAt = Environment.TickCount64;
            if (hides) _edge.Start(); else { _edge.Stop(); Slide(false); }
        }
        Dock();
        if (First && !GivesRoom) WorkArea.Recount();
    }
    public static void AutoHide(bool on) { Theme.Set(p => p.AutoHide = on); if (_running is { } main) foreach (var b in main.All) b.SetHiding(); }
    public static void Float(bool on) { Theme.Set(p => p.Floats = on); if (_running is { } main) foreach (var b in main.All) b.SetHiding(); }

    private void WatchEdge()
    {
        if (!Native.GetCursorPos(out var p)) return;
        long now = Environment.TickCount64; int height = (int)(BarHeight * VisualTreeHelper.GetDpi(this).DpiScaleY);
        bool here = p.X >= _screen.Left && p.X < _screen.Right && p.Y < _screen.Bottom, edge = here && p.Y >= _bottom - 2, over = here && p.Y >= _bottom - height;
        if (!edge) _touchedAt = 0; else if (_touchedAt == 0) _touchedAt = now;
        bool panel = _main.AnyUp || _main._preview.IsVisible; // whatever is open stands on the bar
        bool calls = _apps.Items.Any(i => i.Calls);
        if (_away) { if (!_covered && (panel || calls || edge && now - _touchedAt >= 90)) Slide(false); }
        else if (over || _hot || panel || calls || _held != null) _leftAt = now;
        else if (now - _leftAt > 650) Slide(true);
    }

    private void Slide(bool away)
    {
        if (_away == away) return;
        _away = away; _leftAt = Environment.TickCount64; (_from, _fadeFrom, _began) = (_slide.Y, Islands.Opacity, 0);
        if (!away) Islands.Visibility = Visibility.Visible;
        if (!_moving) { _moving = true; CompositionTarget.Rendering += OnSlide; }
    }

    private void OnSlide(object? s, EventArgs e)
    {
        if (_began == 0) _began = System.Diagnostics.Stopwatch.GetTimestamp();
        double length = (_away ? 210 : 240) * Theme.Time, p = Motion.On ? Math.Min(1, System.Diagnostics.Stopwatch.GetElapsedTime(_began).TotalMilliseconds / length) : 1;
        double move = _away ? p * p : 1 - Math.Pow(1 - p, 3);
        _slide.Y = _from + ((_away ? Depth : 0) - _from) * move; Islands.Opacity = _fadeFrom + ((_away ? 0 : 1) - _fadeFrom) * Math.Min(1, _away ? p : p * 1.4);
        if (p >= 1) { _moving = false; CompositionTarget.Rendering -= OnSlide; if (_away) Islands.Visibility = Visibility.Hidden; }
        AppIsland.Update();
    }
}
