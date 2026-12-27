using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>
/// Glass in place of two things Windows shows by itself: new notifications, and the level when a volume or brightness key is pressed.
/// Windows still decides whether and when; its own window only goes out of sight, and stays when we have nothing to put in its place.
/// So Do not disturb and the choices for each program count as before, and without clearbar all is as it was.
/// </summary>
internal sealed class Popups
{
    [DllImport("user32")] private static extern bool GetWindowRect(IntPtr h, out Native.RECT r);
    [DllImport("user32", SetLastError = true)] private static extern IntPtr RegisterPowerSettingNotification(IntPtr h, ref Guid what, int flags);
    [DllImport("user32")] private static extern bool UnregisterPowerSettingNotification(IntPtr n);
    [DllImport("user32", EntryPoint = "SystemParametersInfoW")] private static extern bool Ask(uint what, uint a, out int value, uint b);
    private static Guid _brightness = new("aded5e82-b909-4619-9949-f5d71dac0bcb");
    private const int Mute = 0xAD, Down = 0xAE, Louder = 0xAF, Away = -32000;

    private readonly IntPtr _bar; private readonly Func<Native.RECT> _screen; private readonly Action _changed; private readonly Func<(double Down, double In)> _corner;
    private bool _on; private IntPtr _listening;

    /// <param name="screen">The screen in use.</param>
    /// <param name="corner">How far from the top and from the right edge notifications have to begin.</param>
    /// <param name="changed">Called when the volume is another one.</param>
    public Popups(IntPtr bar, Func<Native.RECT> screen, Func<(double Down, double In)> corner, Action changed)
    {
        (_bar, _screen, _corner, _changed) = (bar, screen, corner, changed);
        _hold.Tick += (_, _) => Hold(); _end.Tick += (_, _) => { _end.Stop(); _level?.Leave(); };
        _life.Tick += (_, _) => Live();
    }

    public async void Run(bool on)
    {
        if (on == _on) return;
        _on = on;
        foreach (var key in new[] { Mute, Down, Louder }) if (on) Native.RegisterHotKey(_bar, key, 0, (uint)key); else Native.UnregisterHotKey(_bar, key);
        if (on) { _listening = RegisterPowerSettingNotification(_bar, ref _brightness, 0); _volume = Audio.Read(); if (await Notices.Read() is { } now) foreach (var n in now) _known.Add(n.Id); _ready = true; }
        else { if (_listening != IntPtr.Zero) UnregisterPowerSettingNotification(_listening); _listening = IntPtr.Zero; _ready = false; Back(_toast); Back(_flyout); foreach (var t in _shown.ToList()) t.Leave(); _level?.Close(); _level = null; }
    }

    // ---- volume and brightness ----

    private LevelWindow? _level; private readonly DispatcherTimer _end = new() { Interval = TimeSpan.FromMilliseconds(1700) };
    private (int Percent, bool Muted)? _volume; private int _light = -1; private long _volumeAt = -100000; private long _lightAt, _shownAt = -100000;

    /// <summary>One of the volume keys. True if it was ours.</summary>
    public bool Key(int id)
    {
        if (id is not (Mute or Down or Louder)) return false;
        if (Audio.Read() is not var (level, muted)) return true;
        if (id == Mute) { muted = !muted; Audio.Mute(muted); }
        else { level = Math.Clamp(level + (id == Louder ? 2 : -2), 0, 100); if (muted && id == Louder) { muted = false; Audio.Mute(false); } Audio.Set(level); }
        _volume = Audio.Read(); _changed();
        Level(Glyphs.Volume(level, muted), muted ? 0 : level, "Volume");
        return true;
    }

    /// <summary>Windows tells how bright the screen is, at first and after each change.</summary>
    public void Power(IntPtr what, IntPtr data)
    {
        const int changed = 0x8013;
        if (what.ToInt64() != changed || Marshal.PtrToStructure<Guid>(data) != _brightness) return;
        int now = Marshal.ReadInt32(data + 20);
        if (_light >= 0 && now != _light) _lightAt = Environment.TickCount64;
        _light = now;
        if (Environment.TickCount64 - _flyoutAt < 1500) ShowLight(); // the key's own window came first
    }
    private void ShowLight() => Level(Glyphs.Get("Brightness"), _light, "Brightness");

    private void Level(Geometry icon, int percent, string name)
    {
        _shownAt = Environment.TickCount64;
        (_level ??= new LevelWindow()).Put(icon, percent, name, _screen());
        _end.Stop(); _end.Start();
    }

    // ---- the windows of Windows ----

    private IntPtr _toast, _flyout; private Native.RECT _toastPlace, _flyoutPlace; private long _flyoutAt = -100000;
    private readonly DispatcherTimer _hold = new(DispatcherPriority.Send) { Interval = TimeSpan.FromMilliseconds(15) };
    private long _holdUntil;

    /// <summary>A window has just appeared, somewhere in Windows.</summary>
    public void Seen(IntPtr h)
    {
        if (!_on || !_ready || !Native.IsWindowVisible(h)) return;
        switch (Native.Class(h))
        {
            case "Windows.UI.Core.CoreWindow": if (h != _toast && h != _left && IsToast(h) && Uncloaked(h)) Toast(h); break;
            case "XamlExplorerHostIslandWindow": if (h != _flyout && IsFlyout(h)) Flyout(h); break;
        }
    }

    private static bool Uncloaked(IntPtr h) => Native.DwmGetWindowAttribute(h, 14, out var c, 4) == 0 && c == 0;
    private static bool IsToast(IntPtr h)
    {
        Native.GetWindowThreadProcessId(h, out var pid);
        if (!Path.GetFileName(Native.Program(pid).Path).Equals("ShellExperienceHost.exe", StringComparison.OrdinalIgnoreCase)) return false;
        // Other windows of the same program open because somebody wants to use them, and come to the front.
        return Native.Text(h) == "New notification" || System.Globalization.CultureInfo.InstalledUICulture.TwoLetterISOLanguageName != "en" && Native.GetForegroundWindow() != h;
    }
    /// <summary>The small one with a level. The same kind of window also shows the open windows on Alt+Tab, which is much larger.</summary>
    private static bool IsFlyout(IntPtr h) => GetWindowRect(h, out var r) && r.Width is > 60 and < 620 && r.Height is > 20 and < 170;

    private void Flyout(IntPtr h)
    {
        long now = Environment.TickCount64; _flyoutAt = now;
        var volume = Audio.Read(); bool louder = volume != null && (volume != _volume || now - _volumeAt < 1500), lighter = now - _lightAt < 1500;
        if (!louder && !lighter && now - _shownAt > 2500) return; // about something else, such as flight mode
        _flyout = h; GetWindowRect(h, out _flyoutPlace);
        if (louder) { _volume = volume; _changed(); var (level, muted) = volume!.Value; Level(Glyphs.Volume(level, muted), muted ? 0 : level, "Volume"); } else if (lighter) ShowLight(); else { _end.Stop(); _end.Start(); }
        Keep(3000);
    }

    private void Keep(int ms) { _holdUntil = Math.Max(_holdUntil, Environment.TickCount64 + ms); Hold(); _hold.Start(); }
    /// <summary>Windows places its window again while it opens.</summary>
    private void Hold()
    {
        if (_flyout != IntPtr.Zero) { if (Native.IsWindowVisible(_flyout) && Uncloaked(_flyout)) Send(_flyout); else _flyout = IntPtr.Zero; }
        if (_toast != IntPtr.Zero) { if (Native.IsWindowVisible(_toast) && Uncloaked(_toast)) { if (GetWindowRect(_toast, out var r) && r.Left > Away && r.Height > 0) _toastPlace = r; Send(_toast); } else (_toast, _goneAt) = (IntPtr.Zero, Environment.TickCount64); }
        if (_flyout == IntPtr.Zero && _toast == IntPtr.Zero) { _hold.Stop(); _holdUntil = 0; }
        else _hold.Interval = TimeSpan.FromMilliseconds(Environment.TickCount64 < _holdUntil ? 15 : 60);
    }
    private static void Send(IntPtr h) { if (GetWindowRect(h, out var r) && r.Left > Away) Native.SetWindowPos(h, IntPtr.Zero, Away, r.Top, 0, 0, 0x4015); }
    private void Back(IntPtr h)
    {
        if (h == IntPtr.Zero) return;
        var p = h == _toast ? _toastPlace : _flyoutPlace; if (h == _toast) _toast = IntPtr.Zero; else _flyout = IntPtr.Zero;
        if (p.Width > 0) Native.SetWindowPos(h, IntPtr.Zero, p.Left, p.Top, 0, 0, 0x4015);
    }

    // ---- notifications ----

    private readonly HashSet<uint> _known = new(); private bool _ready, _looking; private long _lookAt;
    private readonly List<ToastWindow> _shown = new();
    private readonly DispatcherTimer _life = new() { Interval = TimeSpan.FromMilliseconds(250) };

    private async void Toast(IntPtr h)
    {
        long now = Environment.TickCount64; if (now - _goneAt > 4000) _owed = 0;
        _toast = h; _cameAt = now; GetWindowRect(h, out _toastPlace); Keep(1500); _life.Start();
        for (int i = 0; i < 8 && _toast == h; i++) { if (await LookNew()) { _owed--; return; } if (_owed > 0) { _owed--; return; } await Task.Delay(50); }
        if (_toast != h) return;
        Back(h); // not one that Windows lets us read: its own window shows it
        _left = h;
    }
    private IntPtr _left;
    /// <summary>Windows shows several one after the other in the same window, long after we have shown them all. This many are still to come.</summary>
    private int _owed; private long _cameAt, _goneAt;

    private async Task<bool> LookNew()
    {
        if (_looking) return false;
        _looking = true; _lookAt = Environment.TickCount64;
        try
        {
            var fresh = (await Notices.Read())?.Where(n => _known.Add(n.Id)).OrderBy(n => n.When).ToList();
            if (!_on || fresh is not { Count: > 0 }) return false;
            _owed += fresh.Count;
            foreach (var n in fresh.TakeLast(3)) Show(n);
            return true;
        }
        finally { _looking = false; }
    }

    private void Show(Notice n)
    {
        while (_shown.Count >= 3) { var old = _shown[0]; old.Leave(); _shown.Remove(old); }
        var t = new ToastWindow(n) { Until = Environment.TickCount64 + 1000 * (Ask(0x2016, 0, out var seconds, 0) && seconds is >= 5 and <= 300 ? seconds : 5) };
        t.Original += () => { Back(_toast); t.Leave(); }; t.Gone += async () => { _shown.Remove(t); await Task.Delay((int)(190 * Theme.Time)); Arrange(true); }; // the others close up once it has made way
        _shown.Add(t); Arrange(); _life.Start();
    }

    /// <summary>The newest on top, in the upper right corner of the main screen, clear of what else is there.</summary>
    private (double, double) _at;
    private void Arrange(bool soft = false) { var (y, side) = _corner(); _at = (y, side); foreach (var t in Enumerable.Reverse(_shown).ToList()) { t.Put(Native.PrimaryMonitor(), y, side, soft); y += t.Tall; } }

    private async void Live()
    {
        long now = Environment.TickCount64; bool still = _toast != IntPtr.Zero; if (_shown.Count > 0 && _corner() != _at) Arrange(true); // the drops or a panel came or went
        foreach (var t in _shown.ToList())
        {
            t.HasOriginal = still && _owed <= 0 && t == _shown[^1] && Math.Abs(t.Born - _cameAt) < 2000;
            if (t.IsMouseOver) t.Until = Math.Max(t.Until, now + 1500);
            else if (now > t.Until && !t.HasOriginal) t.Leave(); // an alarm or a call stays for as long as Windows keeps it
        }
        if (still && now - _lookAt > 700) await LookNew(); // the next one uses the same window
        if (_shown.Count == 0 && _toast == IntPtr.Zero) _life.Stop();
    }

    /// <summary>For the bar's timer: a window that was left to Windows has gone.</summary>
    public void Tick() { var v = Audio.Read(); if (v != _volume) (_volume, _volumeAt) = (v, Environment.TickCount64); if (_left != IntPtr.Zero && !Uncloaked(_left)) _left = IntPtr.Zero; }
}

/// <summary>A window of glass that comes and goes by itself and never takes the keyboard.</summary>
internal abstract class FloatWindow : Window
{
    protected const double Air = 28;
    protected readonly GlassPanel Pane = new() { Margin = new Thickness(Air) };
    private Stage? _stage; private bool _leaving;

    protected FloatWindow()
    {
        ShowInTaskbar = false; ShowActivated = false; Topmost = true; UseLayoutRounding = true; WindowStartupLocation = WindowStartupLocation.Manual; Left = Top = -20000;
        SetResourceReference(FontFamilyProperty, "Text"); FontSize = 14; Content = Pane;
        Direct.Make(this, () => Pane, () => { });
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        var h = new WindowInteropHelper(this).Handle; const long noActivation = 0x08000000, tool = 0x80;
        Native.SetWindowLong(h, -20, new IntPtr(Native.GetWindowLong(h, -20).ToInt64() | noActivation | tool));
        HwndSource.FromHwnd(h)!.AddHook((IntPtr _, int msg, IntPtr _, IntPtr _, ref bool handled) => { if (msg != 0x21) return IntPtr.Zero; handled = true; return new IntPtr(3); });
    }

    /// <summary>To a place on a screen, in pixels from its upper left corner, given the scale there. Comes in from <paramref name="dx"/>, <paramref name="dy"/>.</summary>
    protected void Place(Native.RECT screen, Func<DpiScale, Point> where, double dx, double dy, bool soft = false)
    {
        var dpi = IsVisible && !_leaving && Screens.Same(screen, _screen) ? VisualTreeHelper.GetDpi(this) : Screens.Bring(this, screen);
        _screen = screen; _stage ??= new Stage(this, Pane); // still see-through before it is shown
        var p = where(dpi); double x = screen.Left + p.X, y = screen.Top + p.Y; bool fresh = !_up;
        if (fresh || _leaving) { _up = true; _leaving = false; _stage.At(x, y); if (!IsVisible) Show(); Dispatcher.BeginInvoke(() => { if (_up && !_leaving) _stage.In(dx * dpi.DpiScaleX, dy * dpi.DpiScaleY, !fresh); }, DispatcherPriority.Input); }
        else _stage.Move(x, y, soft);
    }
    private bool _up; private Native.RECT _screen;

    public void Leave() { if (!_up || _leaving || _stage == null) return; _leaving = true; Leaving(); var s = VisualTreeHelper.GetDpi(this); _stage.Glide(Way.X * s.DpiScaleX, Way.Y * s.DpiScaleY, 320, () => { if (!_leaving) return; _leaving = _up = false; Left_(); }); }
    /// <summary>Which way it goes, and how far.</summary>
    protected virtual Vector Way => new(0, 12);
    protected virtual void Leaving() { }
    protected virtual void Left_() => Hide();
}

/// <summary>One new notification.</summary>
internal sealed class ToastWindow : FloatWindow
{
    public long Until { get; set; }
    public long Born { get; } = Environment.TickCount64;
    /// <summary>What it takes up, with the gap below.</summary>
    public double Tall => Height - 2 * Air + 10;
    public event Action? Original, Gone;
    private readonly Button _original;
    /// <summary>Whether Windows' own window is still there to be shown.</summary>
    public bool HasOriginal { get => _original.IsVisible; set => _original.Visibility = value ? Visibility.Visible : Visibility.Collapsed; }

    private static Style Of(string key) => (Style)Application.Current.FindResource(key);
    private static Brush Paint(string key) => (Brush)Application.Current.FindResource(key);

    public ToastWindow(Notice n)
    {
        Title = "clearbar toast"; Width = 380 + 2 * Air;
        var target = "shell:AppsFolder\\" + n.AppId; var picture = n.AppId.Length > 0 ? Icons.Get(target) : null; bool known = picture != null;
        FrameworkElement icon = known ? new Image { Source = picture, Width = 18, Height = 18 } : new Viewbox { Width = 16, Child = new System.Windows.Shapes.Path { Data = Glyphs.Get("Bell"), Style = Of("Line") } };
        icon.Margin = new Thickness(0, 0, 10, 0);
        Button Small(string glyph, string name, Action act) { var b = new Button { Style = Of("Press"), Focusable = false, Width = 30, Height = 30, ToolTip = name, Content = new Viewbox { Width = 12, Child = new System.Windows.Shapes.Path { Data = Glyphs.Get(glyph), Style = Of("Line") } } }; AutomationProperties.SetName(b, name); b.Click += (_, e) => { e.Handled = true; act(); }; DockPanel.SetDock(b, Dock.Right); return b; }
        var close = Small("Close", "Close", Leave); _original = Small("More", "Show actions", () => Original?.Invoke()); _original.Visibility = Visibility.Collapsed;
        DockPanel.SetDock(icon, Dock.Left);
        var head = new DockPanel { Height = 30, Margin = new Thickness(0, 0, -6, 4), Children = { close, _original, icon, new TextBlock { Text = n.App, FontSize = 12.5, Foreground = Paint("Quiet"), VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis } } };
        var all = new StackPanel { Children = { head, new TextBlock { Text = n.Title, FontSize = 15, FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap, MaxHeight = 42, TextTrimming = TextTrimming.CharacterEllipsis } } };
        if (n.Body.Length > 0) all.Children.Add(new TextBlock { Text = n.Body, FontSize = 13.5, LineHeight = 19, MaxHeight = 76, Foreground = Paint("Quiet"), TextWrapping = TextWrapping.Wrap, TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(0, 4, 0, 0) });
        Pane.Radius = new CornerRadius(22); Pane.Padding = new Thickness(18, 10, 18, 16); Pane.Content = new Border { Background = Brushes.Transparent, Child = all }; Pane.Decorated = true;
        if (known) { Pane.Cursor = Cursors.Hand; Pane.MouseLeftButtonUp += (_, _) => { Leave(); Shell.Open(target); _ = Notices.Dismiss(n.Id); }; }
        AutomationProperties.SetName(this, n.Title);
        Pane.Measure(new Size(Width, double.PositiveInfinity)); Height = Pane.DesiredSize.Height;
    }

    public void Put(Native.RECT screen, double down, double side, bool soft = false) => Place(screen, s => new Point(screen.Width - (Width - Air + side) * s.DpiScaleX, (down - Air) * s.DpiScaleY), 44, 0, soft);
    protected override Vector Way => new(72, 0); // back to where it came from
    protected override void Leaving() => Gone?.Invoke();
    protected override void Left_() => Close();
}

/// <summary>How loud or how bright, while a key is pressed.</summary>
internal sealed class LevelWindow : FloatWindow
{
    private const double Long = 170;
    private readonly System.Windows.Shapes.Path _icon = new(); private readonly Border _fill = new() { Height = 6, CornerRadius = new CornerRadius(3), HorizontalAlignment = HorizontalAlignment.Left };
    private readonly TextBlock _text = new() { Width = 34, TextAlignment = TextAlignment.Right, FontWeight = FontWeights.SemiBold, VerticalAlignment = VerticalAlignment.Center };

    public LevelWindow()
    {
        Title = "clearbar level"; IsHitTestVisible = false; Width = 296 + 2 * Air; Height = 54 + 2 * Air;
        _icon.SetResourceReference(StyleProperty, "Line"); _fill.SetResourceReference(Border.BackgroundProperty, "Accent");
        var track = new Border { Width = Long, Height = 6, CornerRadius = new CornerRadius(3), Margin = new Thickness(16, 0, 10, 0), Child = _fill }; track.SetResourceReference(Border.BackgroundProperty, "Hover");
        Pane.Radius = new CornerRadius(27); Pane.Decorated = true;
        Pane.Content = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Children = { new Viewbox { Width = 21, Child = _icon }, track, _text } };
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        var h = new WindowInteropHelper(this).Handle; const long through = 0x20; // clicks go to what lies below
        Native.SetWindowLong(h, -20, new IntPtr(Native.GetWindowLong(h, -20).ToInt64() | through));
    }

    internal void Set(Geometry icon, int percent)
    {
        _icon.Data = icon; _text.Text = percent.ToString(); double to = percent == 0 ? 0 : Math.Max(6, Long * percent / 100);
        if (IsVisible && Motion.On) _fill.BeginAnimation(WidthProperty, new System.Windows.Media.Animation.DoubleAnimation(to, TimeSpan.FromMilliseconds(110))); else { _fill.BeginAnimation(WidthProperty, null); _fill.Width = to; }
    }

    public void Put(Geometry icon, int percent, string name, Native.RECT screen)
    {
        Set(icon, percent); AutomationProperties.SetName(this, $"{name} {percent}%");
        double bar = 18 + 58 * Theme.Scale; // it floats just above the bar
        Place(screen, s => new Point((screen.Width - Width * s.DpiScaleX) / 2, screen.Height - (bar + 14 + Height - Air) * s.DpiScaleY), 0, 14);
    }
}
