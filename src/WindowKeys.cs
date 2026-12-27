using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>Where a window has its own minimise, maximise and close, in pixels from the upper right corner of what is seen of it.</summary>
internal sealed record Strip(int Width, int Height, bool Min, bool Max)
{
    [StructLayout(LayoutKind.Sequential)] private struct Size { public int X, Y; }
    [DllImport("user32")] private static extern IntPtr SendMessageTimeoutW(IntPtr h, uint msg, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr result);
    [DllImport("user32")] private static extern bool GetWindowRect(IntPtr h, out Native.RECT r);
    [DllImport("dwmapi")] private static extern int DwmGetWindowAttribute(IntPtr h, int a, out Native.RECT v, int n);
    [DllImport("user32")] private static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32")] private static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("gdi32")] private static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32")] private static extern bool DeleteDC(IntPtr dc);
    [DllImport("gdi32")] private static extern IntPtr CreateCompatibleBitmap(IntPtr dc, int w, int h);
    [DllImport("gdi32")] private static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
    [DllImport("gdi32")] private static extern bool BitBlt(IntPtr to, int x, int y, int w, int h, IntPtr from, int fx, int fy, uint how);
    [DllImport("user32")] private static extern IntPtr GetAncestor(IntPtr h, uint what);

    /// <summary>The window without the invisible frame around it.</summary>
    public static Native.RECT Seen(IntPtr h) => DwmGetWindowAttribute(h, 9, out var r, 16) == 0 ? r : GetWindowRect(h, out r) ? r : default;

    private const int Client = 1, Min_ = 8, Max_ = 9, Close = 20;
    /// <summary>What a window says lies at this point. Null if it does not answer, which is so for programs with more rights than ours.</summary>
    private static int? Ask(IntPtr h, int x, int y) => SendMessageTimeoutW(h, 0x84, IntPtr.Zero, new IntPtr((y << 16) | (x & 0xFFFF)), 2, 60, out var r) == IntPtr.Zero ? null : (int)r.ToInt64();

    /// <summary>Asks the window itself. Null where it keeps its buttons to itself or has none: such a window is left alone. Not on the thread of the interface.</summary>
    public static Strip? Of(IntPtr h, double dpi)
    {
        var f = Seen(h); if (f.Width < 260 * dpi || f.Height < 80 * dpi) return null;
        int x = f.Right - (int)(22 * dpi), y = f.Top + (int)(16 * dpi); if (Ask(h, x, y) is not { } first) return null;
        if (first == Close)
        {
            long style = Native.GetWindowLong(h, -16).ToInt64();
            if (GetWindowRect(h, out var whole) && DwmGetWindowAttribute(h, 5, out var own, 16) == 0 && own.Width > 40 * dpi) // drawn by Windows, which knows best
            {
                bool min = (style & 0x20000) != 0, max = (style & 0x10000) != 0; int right = whole.Left + own.Right, width = f.Right - (whole.Left + own.Left);
                return right >= f.Right - 12 * dpi && width < 240 * dpi ? new Strip(width, Math.Max(own.Bottom - (f.Top - whole.Top), (int)(24 * dpi)), min || max, min || max) : null;
            }
            return Measure(h, f, x, y, dpi);
        }
        if (first != Client) return null;
        Strip? found = null; int tries = 0; // File Explorer and others have a part of their own for the title
        Native.EnumChildWindows(h, (c, _) =>
        {
            if (!Native.IsWindowVisible(c) || !GetWindowRect(c, out var r) || r.Left > x || r.Right < x || r.Top > y || r.Bottom < y) return true;
            if (++tries > 12) return false;
            if (Ask(c, x, y) == Close) found = Measure(c, f, x, y, dpi);
            return found == null;
        }, IntPtr.Zero);
        return found;
    }

    private static Strip? Measure(IntPtr part, Native.RECT f, int x, int y, double dpi)
    {
        int left = x, step = Math.Max(2, (int)(3 * dpi)); bool min = false, max = false;
        for (int at = x; at > f.Right - 240 * dpi; at -= step)
        {
            var k = Ask(part, at, y); if (k == null) return null;
            if (k is not (Close or Max_ or Min_)) break;
            left = at; min |= k == Min_; max |= k == Max_;
        }
        int bottom = y; for (int at = y; at < f.Top + 64 * dpi; at += step) { if (Ask(part, x, at) != Close) break; bottom = at; }
        int width = f.Right - left, height = bottom + step - f.Top;
        return width < 30 * dpi || width > 236 * dpi || height < 22 * dpi ? null : new Strip(width, height, min, max);
    }

    /// <summary>One column of the title bar just left of the buttons, from top to bottom. Null while something lies over it.</summary>
    public int[]? Colours(IntPtr h, Native.RECT f, double dpi)
    {
        int x = f.Right - Width - (int)Math.Ceiling(4 * dpi);
        foreach (var y in new[] { f.Top + 3, f.Top + Height - 3 }) if (GetAncestor(Native.WindowFromPoint(new Native.POINT { X = x, Y = y }), 2) != h) return null;
        var screen = GetDC(IntPtr.Zero); var memory = CreateCompatibleDC(screen); var map = CreateCompatibleBitmap(screen, 1, Height); var old = SelectObject(memory, map);
        try
        {
            if (!BitBlt(memory, 0, 0, 1, Height, screen, x, f.Top, 0x00CC0020)) return null;
            SelectObject(memory, old); var image = Imaging.CreateBitmapSourceFromHBitmap(map, IntPtr.Zero, Int32Rect.Empty, null); var px = new int[Height];
            new FormatConvertedBitmap(image, PixelFormats.Bgr32, null, 0).CopyPixels(px, 4, 0);
            px[0] = px[Math.Min(2, Height - 1)]; int main = px[Math.Min((int)(5 * dpi), Height - 1)];
            for (int i = 0; i < Height; i++) if (Far(px[i], main) > 60) px[i] = main; // a letter or an icon, not the bar itself
            return px;
        }
        finally { SelectObject(memory, old); Native.DeleteObject(map); DeleteDC(memory); ReleaseDC(IntPtr.Zero, screen); }
    }
    private static int Far(int a, int b) => Math.Abs((a >> 16 & 255) - (b >> 16 & 255)) + Math.Abs((a >> 8 & 255) - (b >> 8 & 255)) + Math.Abs((a & 255) - (b & 255));
}

/// <summary>The glass drop with the three buttons, over those of one window.</summary>
internal sealed class KeysWindow : Window
{
    private const double Flare = 11;
    private readonly Grid _root = new() { ClipToBounds = true }; private readonly Border _back = new(); private readonly System.Windows.Shapes.Path _glass = new() { StrokeThickness = 1, IsHitTestVisible = false };
    private readonly Grid _cells = new(); private Strip? _strip; private bool _zoomed, _light; private int[]? _colours;
    public IntPtr Handle { get; private set; }
    public IntPtr Target { get; }

    public KeysWindow(IntPtr target)
    {
        Target = target; Title = "clearbar window buttons"; WindowStyle = WindowStyle.None; AllowsTransparency = true; Background = Brushes.Transparent; ShowInTaskbar = false; ShowActivated = false; ResizeMode = ResizeMode.NoResize; UseLayoutRounding = true;
        WindowStartupLocation = WindowStartupLocation.Manual; Left = Top = -32000; Width = Height = 10; _root.Children.Add(_back); _root.Children.Add(_glass); _root.Children.Add(_cells); Content = _root;
        Handle = new WindowInteropHelper(this).EnsureHandle(); const long noActivate = 0x08000000, tool = 0x80;
        Native.SetWindowLong(Handle, -20, new IntPtr(Native.GetWindowLong(Handle, -20).ToInt64() | noActivate | tool));
        HwndSource.FromHwnd(Handle)!.AddHook((IntPtr _, int msg, IntPtr _, IntPtr _, ref bool handled) => { if (msg != 0x21) return IntPtr.Zero; handled = true; return new IntPtr(3); }); // takes the click, never the focus
    }

    /// <summary>Draws it for this window. Nothing happens if it looks like that already.</summary>
    public void Dress(Strip strip, int[] colours, bool zoomed, double dpi)
    {
        if (strip == _strip && zoomed == _zoomed && _colours != null && colours.AsSpan().SequenceEqual(_colours)) return;
        (_strip, _zoomed, _colours) = (strip, zoomed, colours); int border = zoomed ? 0 : 1; double w = strip.Width / dpi, h = strip.Height / dpi;
        int main = colours[colours.Length / 2]; _light = (main >> 16 & 255) * 0.3 + (main >> 8 & 255) * 0.59 + (main & 255) * 0.11 > 140;
        var column = BitmapSource.Create(1, colours.Length, 96, 96, PixelFormats.Bgr32, null, colours, 4); column.Freeze();
        _back.Background = new ImageBrush(column) { Stretch = Stretch.Fill }; _back.CornerRadius = new CornerRadius(0, zoomed ? 0 : 7, 0, 0); _back.Margin = new Thickness(0, border / dpi, border / dpi, 0);
        double tall = Math.Clamp(h - 4, 24, 37), r = Math.Min(15, tall * 0.5 - 1);
        var g = new StreamGeometry();
        using (var c = g.Open())
        {
            double l = 0.5, e = w - 0.5, t = border / dpi, b = tall - 0.5;
            c.BeginFigure(new Point(l, t), true, false); c.BezierTo(new Point(l + Flare * 0.62, t), new Point(l + Flare, t + Flare * 0.35), new Point(l + Flare, t + Flare), true, true);
            c.LineTo(new Point(l + Flare, b - r), true, true); c.ArcTo(new Point(l + Flare + r, b), new System.Windows.Size(r, r), 0, false, SweepDirection.Counterclockwise, true, true); c.LineTo(new Point(e - Flare - r, b), true, true);
            c.ArcTo(new Point(e - Flare, b - r), new System.Windows.Size(r, r), 0, false, SweepDirection.Counterclockwise, true, true); c.LineTo(new Point(e - Flare, t + Flare), true, true);
            c.BezierTo(new Point(e - Flare, t + Flare * 0.35), new Point(e - Flare * 0.62, t), new Point(e, t), true, true);
        }
        g.Freeze(); _glass.Data = g; _glass.Fill = _light ? Fade(Color.FromArgb(0x50, 255, 255, 255), Color.FromArgb(0xC8, 255, 255, 255)) : Fade(Color.FromArgb(0x0C, 255, 255, 255), Color.FromArgb(0x24, 255, 255, 255));
        _glass.Stroke = _light ? Fade(Color.FromArgb(0x08, 30, 45, 70), Color.FromArgb(0x30, 30, 45, 70)) : Fade(Color.FromArgb(0x0A, 255, 255, 255), Color.FromArgb(0x4C, 255, 255, 255));
        _root.Clip = zoomed ? null : new RectangleGeometry(new Rect(-20, 0, w + 20, h + 20), 8, 8);
        _cells.Children.Clear(); _cells.ColumnDefinitions.Clear(); _cells.Height = h; _cells.VerticalAlignment = VerticalAlignment.Top;
        var all = new List<(string Name, string Glyph, uint Do)>(); if (strip.Min) all.Add(("Minimise", "WindowMin", 0xF020)); if (strip.Max) all.Add((zoomed ? "Restore" : "Maximise", zoomed ? "WindowBack" : "WindowMax", zoomed ? 0xF120u : 0xF030u)); all.Add(("Close", "WindowClose", 0xF060));
        double inner = (w - 2 * Flare - 8) / all.Count; // the outer ones also have the rim, so that the corner of the screen closes
        for (int i = 0; i < all.Count; i++) { bool first = i == 0, last = i == all.Count - 1; _cells.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(inner + (first ? Flare + 4 : 0) + (last ? Flare + 4 : 0)) }); var cell = Cell(all[i].Name, all[i].Glyph, all[i].Do, inner, tall, new Thickness(first ? Flare + 4 : 0, 0, last ? Flare + 4 : 0, 0)); Grid.SetColumn(cell, i); _cells.Children.Add(cell); }
    }
    /// <summary>From the edge, where the glass begins, to its lower rim, where it catches the light.</summary>
    private static Brush Fade(Color top, Color low) { var x = new LinearGradientBrush(top, low, 90); x.Freeze(); return x; }

    /// <summary>Thin lines, ten units wide like those of Windows.</summary>
    private static Geometry Sign(string name)
    {
        var g = Geometry.Parse(name switch { "WindowMin" => "M0,5.5 H10", "WindowMax" => "M2,0.5 H8 A1.5,1.5 0 0 1 9.5,2 V8 A1.5,1.5 0 0 1 8,9.5 H2 A1.5,1.5 0 0 1 0.5,8 V2 A1.5,1.5 0 0 1 2,0.5 Z", "WindowBack" => "M2,2.5 H6 A1.5,1.5 0 0 1 7.5,4 V8 A1.5,1.5 0 0 1 6,9.5 H2 A1.5,1.5 0 0 1 0.5,8 V4 A1.5,1.5 0 0 1 2,2.5 Z M2.8,0.5 H7.5 A2,2 0 0 1 9.5,2.5 V7.2", _ => "M0.5,0.5 L9.5,9.5 M9.5,0.5 L0.5,9.5" }); g.Freeze(); return g;
    }
    private static Brush Soft(byte a, byte r, byte g, byte b) { var x = new SolidColorBrush(Color.FromArgb(a, r, g, b)); x.Freeze(); return x; }

    private static readonly ControlTemplate Plain = MakePlain();
    private static ControlTemplate MakePlain() { var b = new FrameworkElementFactory(typeof(Border)); b.SetValue(Border.BackgroundProperty, Brushes.Transparent); b.AppendChild(new FrameworkElementFactory(typeof(ContentPresenter))); return new ControlTemplate(typeof(Button)) { VisualTree = b }; }

    private Button Cell(string name, string glyph, uint act, double wide, double tall, Thickness rim)
    {
        bool close = act == 0xF060; var ink = _light ? Soft(0xC4, 24, 30, 38) : Soft(0xDC, 255, 255, 255);
        var lit = new Border { CornerRadius = new CornerRadius(8), Opacity = 0, Background = close ? (Brush)FindResource("Accent") : _light ? Soft(0x1C, 20, 40, 70) : Soft(0x30, 255, 255, 255) };
        var icon = new System.Windows.Shapes.Path { Data = Sign(glyph), Stroke = ink, StrokeThickness = 1, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, Width = 10, Height = 10, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        var inside = new Grid { Width = Math.Min(30, wide - 4), Height = Math.Min(22, tall - 6), VerticalAlignment = VerticalAlignment.Top, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(rim.Left, Math.Round((tall - Math.Min(22, tall - 6)) / 2), rim.Right, 0), Children = { lit, icon } };
        var b = new Button { Template = Plain, Focusable = false, Content = inside, ToolTip = name }; ToolTipService.SetInitialShowDelay(b, 900); AutomationProperties.SetName(b, name);
        void Glow(double to) { lit.BeginAnimation(OpacityProperty, new DoubleAnimation(to, TimeSpan.FromMilliseconds(Motion.On ? 130 * Theme.Time : 0))); if (close) icon.Stroke = to > 0 ? (Brush)FindResource("OnAccent") : ink; }
        b.MouseEnter += (_, _) => Glow(1); b.MouseLeave += (_, _) => Glow(0); b.PreviewMouseLeftButtonDown += (_, _) => Glow(0.7);
        b.Click += (_, _) => { Glow(0); Press(act); };
        if (act is 0xF030 or 0xF120) b.MouseRightButtonUp += (_, e) => { e.Handled = true; Native.SetForegroundWindow(Target); Dispatcher.BeginInvoke(() => BarWindow.Win((byte)'Z'), DispatcherPriority.Background); };
        return b;
    }

    /// <summary>
    /// Windows drops the usual message for these if the menu of the window has not been brought up to date, so maximising goes the direct way.
    /// Minimising asks first, because some programs go to the tray instead.
    /// </summary>
    private async void Press(uint act)
    {
        const int maximise = 3, minimise = 6, restore = 9;
        if (act is 0xF030 or 0xF120) { Native.ShowWindowAsync(Target, act == 0xF030 ? maximise : restore); return; }
        Native.PostMessage(Target, 0x112, new IntPtr(act), IntPtr.Zero); if (act != 0xF020) return;
        await Task.Delay(150); if (Native.IsWindowVisible(Target) && !Native.IsIconic(Target)) Native.ShowWindowAsync(Target, minimise);
    }

    public void Appear()
    {
        if (IsVisible) return;
        _root.BeginAnimation(OpacityProperty, null); _root.Opacity = 1; Show(); if (Motion.On) _root.BeginAnimation(OpacityProperty, new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(150 * Theme.Time)) { FillBehavior = FillBehavior.Stop });
    }

    /// <summary>For pictures and checks.</summary>
    internal FrameworkElement Take() { Content = null; return _root; }
}

/// <summary>Lays our own minimise, maximise and close over those of the windows on the bar. Nothing is changed inside of any program.</summary>
internal sealed class WindowKeys
{
    private sealed class One(KeysWindow window) { public readonly KeysWindow Window = window; public Strip? Strip; public Native.RECT Seen; public bool Zoomed, Moving, Busy, Asked, Again; public double Dpi; public long Changed; public IntPtr Hook; public int[]? Colours; public int Tries; /* a new window may not have built its title yet */ public const int Enough = 6; }
    [DllImport("user32")] private static extern bool IsZoomed(IntPtr h);
    [DllImport("user32")] private static extern uint GetDpiForWindow(IntPtr h);

    private readonly BarWindow _bar; private readonly Dictionary<IntPtr, One> _all = new(); private readonly List<IntPtr> _hooks = new(); private readonly Native.WinEventProc _on;
    private readonly DispatcherTimer _settle = new(DispatcherPriority.Input) { Interval = TimeSpan.FromMilliseconds(50) }, _slow = new() { Interval = TimeSpan.FromSeconds(1) };
    private static WindowKeys? _running;

    public WindowKeys(BarWindow bar) { _bar = bar; _on = OnEvent; _settle.Tick += (_, _) => Settle(); _slow.Tick += (_, _) => { Sync(); if (_all.TryGetValue(Native.GetForegroundWindow(), out var front)) Look(front, true); }; _running = this; }

    public static void Switch(bool on) { Theme.Set(p => p.WindowKeys = on); _running?.Start(); }
    public static void Allow(string target, bool on) { Theme.Set(p => { p.KeysNot.RemoveAll(t => t.Equals(target, StringComparison.OrdinalIgnoreCase)); if (!on) p.KeysNot.Add(target); }); _running?.Sync(); }
    /// <summary>Whether the windows of this program say where their buttons are. Null as long as that is not known.</summary>
    public static bool? Knows(AppItem app) { var all = app.Windows.Select(h => _running?._all.GetValueOrDefault(h)).OfType<One>().Where(o => o.Strip != null || o.Tries >= One.Enough).ToList(); return all.Count == 0 ? null : all.Any(o => o.Strip != null); }

    /// <summary>Begins or ends, as the switch says.</summary>
    public void Start()
    {
        if (Theme.Now.WindowKeys == _slow.IsEnabled) return;
        if (!Theme.Now.WindowKeys) { Stop(); return; }
        foreach (var (from, to) in new (uint, uint)[] { (0x3, 0x3), (0xA, 0xB), (0x16, 0x17), (0x8001, 0x8003), (0x8017, 0x8018) }) _hooks.Add(Native.SetWinEventHook(from, to, IntPtr.Zero, _on, 0, 0, 0));
        _slow.Start(); Sync();
    }
    public void Stop()
    {
        _slow.Stop(); _settle.Stop(); foreach (var h in _hooks) Native.UnhookWinEvent(h); _hooks.Clear();
        foreach (var h in _all.Keys.ToList()) Drop(h);
    }
    private void Drop(IntPtr h) { if (!_all.Remove(h, out var o)) return; if (o.Hook != IntPtr.Zero) Native.UnhookWinEvent(o.Hook); o.Window.Close(); }

    private void OnEvent(IntPtr hook, uint ev, IntPtr h, int obj, int child, uint thread, uint time)
    {
        if (obj != 0 || child != 0) return;
        if (!_all.TryGetValue(h, out var o)) { if (ev is 0x3 or 0x8002 or 0x8018 or 0x17) Later(); return; }
        switch (ev)
        {
            case 0xA: o.Moving = true; o.Window.Hide(); break;
            case 0xB: o.Moving = false; Moved(o); break;
            case 0x16 or 0x8001 or 0x8003 or 0x8017: o.Window.Hide(); Later(); break;
            case 0x3: Order(o); Look(o, true); Recolour(o); Later(); break;
            case 0x800B: if (!o.Moving && !Screens.Same(Strip.Seen(h), o.Seen)) Moved(o); break;
            default: Moved(o); break;
        }
    }
    private void Moved(One o) { o.Window.Hide(); o.Changed = Environment.TickCount64; _settle.Start(); }
    private bool _later; private async void Later() { if (_later) return; _later = true; await Task.Delay(140); _later = false; Sync(); }

    /// <summary>Once a window has come to rest, its buttons are put in place.</summary>
    private void Settle()
    {
        bool any = false; long now = Environment.TickCount64;
        foreach (var o in _all.Values.Where(o => o.Changed != 0).ToList()) if (now - o.Changed < 130) any = true; else { o.Changed = 0; Look(o, false); }
        if (!any) _settle.Stop();
    }

    /// <summary>One for each window that is on the bar and in sight.</summary>
    private void Sync()
    {
        if (!_slow.IsEnabled) return;
        var want = _bar.Programs.Where(h => _bar.TargetOf(h) is { } t && !Theme.Now.KeysNot.Contains(t, StringComparer.OrdinalIgnoreCase)).ToHashSet();
        foreach (var h in _all.Keys.Where(h => !want.Contains(h)).ToList()) Drop(h);
        foreach (var h in want)
        {
            if (!_all.TryGetValue(h, out var o))
            {
                if (!InSight(h)) continue;
                _all[h] = o = new One(new KeysWindow(h)); uint thread = Native.GetWindowThreadProcessId(h, out var id); o.Hook = Native.SetWinEventHook(0x800B, 0x800B, IntPtr.Zero, _on, id, thread, 0); Look(o, false); continue;
            }
            if (!InSight(h)) { o.Window.Hide(); continue; }
            if (o.Moving || o.Changed != 0) continue;
            if (!o.Window.IsVisible || !Screens.Same(Strip.Seen(h), o.Seen)) Look(o, false); else Order(o);
        }
    }
    private static bool InSight(IntPtr h) => Native.IsWindowVisible(h) && !Native.IsIconic(h) && !(Native.DwmGetWindowAttribute(h, 14, out var hidden, 4) == 0 && hidden != 0);

    /// <summary>Finds out where the buttons are and which colour lies behind them, away from this thread, and then lays ours over them.</summary>
    private async void Look(One o, bool colourOnly)
    {
        if (o.Busy) { o.Again |= !colourOnly; return; }
        var h = o.Window.Target; if (!InSight(h) || o.Moving) return;
        o.Busy = true;
        try
        {
            var seen = Strip.Seen(h); bool zoomed = IsZoomed(h); double dpi = GetDpiForWindow(h) / 96.0; if (dpi <= 0) return;
            bool alike = o.Asked && zoomed == o.Zoomed && dpi == o.Dpi && seen.Width == o.Seen.Width && seen.Height == o.Seen.Height; var strip = o.Strip; if (!alike) o.Tries = 0; bool same = alike && (strip != null || o.Tries >= One.Enough);
            if (colourOnly) { if (!same || strip == null) return; await Task.Delay(60); }
            var colours = await Task.Run(() => { if (!same) strip = Strip.Of(h, dpi); return strip?.Colours(h, seen, dpi); });
            if (!_all.ContainsKey(h) || o.Moving || !InSight(h) || !Screens.Same(Strip.Seen(h), seen)) { if (!colourOnly && _all.ContainsKey(h) && !o.Moving) { o.Changed = Environment.TickCount64; _settle.Start(); } return; }
            (o.Asked, o.Strip, o.Zoomed, o.Dpi, o.Seen) = (true, strip, zoomed, dpi, seen); if (strip == null) o.Tries++; if (colours != null) o.Colours = colours;
            if (strip == null || o.Colours == null || o.Colours.Length != strip.Height) { o.Window.Hide(); return; }
            o.Window.Dress(strip, o.Colours, zoomed, dpi); Place(o); if (!o.Window.IsVisible) { o.Window.Appear(); Place(o); } Order(o); if (!colourOnly) Recolour(o);
        }
        catch (Exception e) { Log.Write("window buttons", e); }
        finally { o.Busy = false; if (o.Again) { o.Again = false; o.Changed = Environment.TickCount64; _settle.Start(); } }
    }

    /// <summary>A title bar glides to another colour as its window comes to the front, so it is looked at once more.</summary>
    private async void Recolour(One o) { await Task.Delay(380); if (_all.ContainsKey(o.Window.Target)) Look(o, true); }

    private static void Place(One o) => Native.SetWindowPos(o.Window.Handle, IntPtr.Zero, o.Seen.Right - o.Strip!.Width, o.Seen.Top, o.Strip.Width, o.Strip.Height, 0x14);

    /// <summary>Directly above its window, and below everything that lies above that.</summary>
    private static void Order(One o)
    {
        const uint above = 3, still = 0x13; const long topmost = 8; var h = o.Window.Target; var mine = o.Window.Handle; if (!o.Window.IsVisible) return;
        bool Top(IntPtr w) => (Native.GetWindowLong(w, -20).ToInt64() & topmost) != 0;
        var over = Native.GetWindow(h, above); if (over == mine) return;
        while (over != IntPtr.Zero && !Native.IsWindowVisible(over)) { over = Native.GetWindow(over, above); if (over == mine) return; }
        if (Top(h)) { Native.SetWindowPos(mine, over == IntPtr.Zero || !Top(over) ? new IntPtr(-1) : over, 0, 0, 0, 0, still); return; }
        if (over != IntPtr.Zero && !Top(over)) { Native.SetWindowPos(mine, over, 0, 0, 0, 0, still); return; }
        Native.SetWindowPos(mine, new IntPtr(-1), 0, 0, 0, 0, still); Native.SetWindowPos(mine, new IntPtr(-2), 0, 0, 0, 0, still); // to the front of the ordinary windows
    }
}
