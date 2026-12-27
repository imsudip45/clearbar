using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;

namespace Clearbar;

public partial class BarWindow : Window
{
    private static double BarHeight => 76 * Theme.Scale; // the dock and the air around it
    private static double Whole => 156 * Theme.Scale; // and what the icons need to grow and hop, and their names
    /// <summary>The one on the main screen, which does the work. Those on other screens show the same programs, and share its panels.</summary>
    private readonly BarWindow _main;
    private bool First => _main == this;
    private readonly List<(string Name, BarWindow Bar)> _others = new();
    private static BarWindow? _running;
    /// <summary>The windows of all bars.</summary>
    public static List<IntPtr> Handles { get; } = new();
    private Native.RECT _screen;

    private readonly AppList _apps;
    private readonly SearchPanel _search;
    private readonly QuickPanel _quick;
    private readonly CalendarPanel _calendar;
    private readonly PreviewPanel _preview;
    private readonly TrayPanel _tray;
    private readonly OptionsPanel _options;
    private readonly StartPanel _start;
    private readonly NoticesPanel _notices;
    private readonly MonitorPanel _monitor;
    /// <summary>The line at the top of the same screen.</summary>
    private readonly TopWindow _top;
    internal Native.RECT Ground => _screen;
    internal IEnumerable<IntPtr> Programs => _apps.Known;
    internal bool Owns(IntPtr window) => _apps.Has(window);
    internal string? TargetOf(IntPtr window) => _apps.Of(window);
    private WindowKeys? _keys;
    private WelcomePanel? _welcome;
    private bool _covered, _told; // a program fills the screen; Windows said so
    private readonly long _born = Environment.TickCount64;
    private string _searchKeys = "";
    private readonly DispatcherTimer _tick = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly DispatcherTimer _soon = new() { Interval = TimeSpan.FromMilliseconds(120) };
    private readonly List<IntPtr> _hooks = new();
    private readonly Native.WinEventProc _onWindow; // kept, so that it isn't collected while Windows calls it
    private readonly uint _message = Native.RegisterWindowMessage("clearbar-appbar"), _explorerStarted = Native.RegisterWindowMessage("TaskbarCreated"), _shellHook = Native.RegisterWindowMessage("SHELLHOOK");
    [DllImport("user32")] private static extern bool RegisterShellHookWindow(IntPtr h);
    [DllImport("user32")] private static extern IntPtr GetAncestor(IntPtr h, uint what);
    [DllImport("user32")] private static extern void keybd_event(byte key, byte scan, uint flags, IntPtr extra);
    private IntPtr _handle;
    private int _seconds;

    public BarWindow() : this(null, Native.PrimaryMonitor()) { }

    private BarWindow(BarWindow? main, Native.RECT screen)
    {
        InitializeComponent();
        (_main, _screen) = (main ?? this, screen);
        (_apps, _search, _quick, _calendar, _preview, _tray, _options, _start, _notices, _monitor) = main == null ? (new(), new(), new(), new(), new(), new(), new(), new(), new(), new()) : (main._apps, main._search, main._quick, main._calendar, main._preview, main._tray, main._options, main._start, main._notices, main._monitor);
        Apps.ItemsSource = _apps.Items;
        _onWindow = (_, ev, h, obj, _, _, _) =>
        {
            const uint gone = 0x8001, shown = 0x8002, hidden = 0x8003, root = 2;
            if (obj != 0 || ev == gone && !_apps.Has(h) || ev is shown or hidden && GetAncestor(h, root) != h) return; // most of these are parts inside of windows
            _popups?.Seen(h);
            if (Taskbar.Replaced && Taskbar.Is(h)) Taskbar.Keep();
            if (!_soon.IsEnabled) _soon.Start();
        };
        AppIsland.MouseRightButtonUp += OnBarMenu;
        Theme.SizeChanged += OnSize;
        Resize(); SetUpHiding(); FillEnds(); _apps.Items.CollectionChanged += OnApps;
        _top = new TopWindow(this); _top.TrayIcons.ItemsSource = Tray.OnBar; FillParts(); ShowTray(); ShowUnread();
        if (!First) return;
        _start.Bar = () => _apps.Items; _quick.Bar = () => _apps.Items; _quick.OpenMonitor = () => Active().OpenMonitor(); _quick.ShowDesktop = ShowDesktop; OptionsPanel.ArrangeTiles = () => { Only(_quick); _quick.Arranging(); if (!_quick.IsUp) Active().OpenQuick(); }; _quick.OpenSettings = () => Active().OpenOptions(OptionsPanel.LookTab); _start.PinToBar = _apps.Pin;
        _start.Search = text => { _search.Begin = text; Active().OnSearch(this, new RoutedEventArgs()); };
        _notices.Changed += () => { foreach (var b in All) b.ShowUnread(); };
        Meter.Page = from => (All.FirstOrDefault(b => b._top == Window.GetWindow(from)) ?? this).OpenMonitor();
        Tray.Changed += () => { foreach (var b in All) b.ShowTray(); if (!Tray.On) _tray.Dismiss(false); };
        _soon.Tick += (_, _) => { _soon.Stop(); _apps.Refresh(); LookCovered(); };
        _tick.Tick += (_, _) => Tick();
        _quick.Changed += UpdateStatus;
        Parts.Changed += () => { foreach (var b in All) b.FillParts(); };
        _search.Bar = () => _apps.Items; _preview.IsVisibleChanged += (_, _) => Stir();
    }

    private void OnSize() { Resize(); Dock(); }

    // ---- the other screens ----

    /// <summary>A bar for each screen that is connected, and none for those that are gone. Costs next to nothing when all is as it was.</summary>
    private void Spread()
    {
        var all = Screens.All();
        var wanted = Theme.Now.EveryScreen ? all.Where(s => !s.First).ToList() : new();
        foreach (var gone in _others.Where(o => wanted.All(s => s.Name != o.Name)).ToList()) { _others.Remove(gone); gone.Bar.Close(); }
        foreach (var (name, place, _) in wanted)
        {
            var bar = _others.FirstOrDefault(o => o.Name == name).Bar;
            if (bar == null) { bar = new BarWindow(this, place); _others.Add((name, bar)); bar.Show(); }
            else if (!Screens.Same(bar._screen, place)) { bar._screen = place; bar.Dock(); }
        }
        if (all.FirstOrDefault(s => s.First) is { Name: not null } first && !Screens.Same(first.Place, _screen)) Dock();
    }

    public static void Everywhere(bool on) { Theme.Set(p => p.EveryScreen = on); if (_running?._options is { IsUp: true } page) page.Hold(900); _running?.Spread(); Taskbar.Keep(); }

    private IEnumerable<BarWindow> All => _others.Select(o => o.Bar).Prepend(this);

    /// <summary>The bar makes way for a program that fills its screen, and only there.</summary>
    private void LookCovered()
    {
        foreach (var b in All)
        {
            bool covered = b._told || _apps.Covered(b._screen);
            if (covered == b._covered) continue;
            b._covered = covered; b._top.Cover(covered);
            Native.SetWindowPos(b._handle, new IntPtr(covered ? 1 : -1), 0, 0, 0, 0, 0x13);
        }
        foreach (var b in All) b._top.Look();
    }

    private void ShowTray() => _top.TrayBox.Visibility = Tray.On ? Visibility.Visible : Visibility.Collapsed;
    private void FillParts() { _top.PartsBox.Children.Clear(); foreach (var (id, _, _, _) in Parts.All) if (Parts.Has(id)) _top.PartsBox.Children.Add(Parts.Make(id)); }

    /// <summary>No wider than needed, in steps, as Windows copies the whole window with every movement in it.</summary>
    private void Lie()
    {
        var dpi = VisualTreeHelper.GetDpi(this); double scale = Islands.LayoutTransform.Value.M11, need = 14 + 17 + Slot * (_apps.Items.Count + 3);
        int tall = (int)Math.Round(Whole * dpi.DpiScaleY), wide = Math.Min(_screen.Width, ((int)((need * scale + 250 * Theme.Scale) * dpi.DpiScaleX) / 160 + 1) * 160), left = _screen.Left + (_screen.Width - wide) / 2;
        var now = (left, _bottom - tall, wide, tall); if (_lies == now) return;
        _lies = now; Native.SetWindowPos(_handle, new IntPtr(_covered ? 1 : -1), left, _bottom - tall, wide, tall, 0x10);
    }
    private (int, int, int, int) _lies;

    private void Room()
    {
        double whole = _screen.Width / VisualTreeHelper.GetDpi(this).DpiScaleX / Theme.Scale;
        double need = 14 + 17 + Slot * (_apps.Items.Count + 3), fits = Math.Clamp((whole - 110) / need, 0.4, 1), scale = Theme.Scale * fits; // with many programs all of it gets smaller
        if (Islands.LayoutTransform is not ScaleTransform now || Math.Abs(now.ScaleX - scale) > 0.001) Islands.LayoutTransform = new ScaleTransform(scale, scale);
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        _handle = new WindowInteropHelper(this).Handle;
        // A click on the bar must not take the focus away from the window in use; and the bar is no window to switch to.
        const long noActivate = 0x08000000, tool = 0x80;
        Native.SetWindowLong(_handle, -20, new IntPtr(Native.GetWindowLong(_handle, -20).ToInt64() | noActivate | tool));
        HwndSource.FromHwnd(_handle)!.AddHook(OnMessage);
        var d = Data(); d.Callback = _message;
        Native.SHAppBarMessage(0, ref d);
        Handles.Add(_handle);
        SetHiding();
        Taskbar.Changed += Dock;
        _top.Open();
        if (!First) { _top.SearchButton.ToolTip = _main._top.SearchButton.ToolTip; _main.UpdateStatus(); return; }
        _running = this;
        RegisterShellHookWindow(_handle); // tells when a program flashes a window
        foreach (var (from, to) in new (uint, uint)[] { (0x3, 0x3), (0x8001, 0x8003), (0x8017, 0x8018), (0xB, 0xB), (0x16, 0x17) }) // front window; closed, shown, hidden; cloaked; moved; minimised
            _hooks.Add(Native.SetWinEventHook(from, to, IntPtr.Zero, _onWindow, 0, 0, 0));
        _apps.Refresh(); UpdateStatus();
        _tick.Start();
        SetSearchKeys();
        const uint win = 8, once = 0x4000;
        _signal = Native.RegisterHotKey(_handle, 2, win | once, WinKey.Signal);
        Taskbar.Changed += SetStartKey;
        _popups = new Popups(_handle, () => Active()._screen, Corner, UpdateStatus);
        Taskbar.Changed += SetPopups;
        Taskbar.Bar = _handle;
        Spread();
        Taskbar.Keep();
        Dispatcher.BeginInvoke(() => { Menus.Prepare(); _search.Prepare(); _quick.Prepare(); _calendar.Prepare(); _tray.Prepare(); _options.Prepare(); _start.Prepare(); _notices.Prepare(); _notices.Watch(); _monitor.Prepare(); if (Theme.Now.TrayIcons) Tray.Start(); (_keys = new WindowKeys(this)).Start(); OptionsPanel.OpenApps = () => _apps.Items.Where(a => a.Running); }, DispatcherPriority.ApplicationIdle);
    }

    /// <summary>The bar with other programs in it, taken out of its window. For pictures only.</summary>
    internal FrameworkElement Picture(IEnumerable<AppItem> programs, bool hover = false)
    {
        Apps.ItemsSource = programs;
        if (hover) Islands.Loaded += (_, _) => { Islands.UpdateLayout(); (_level, _x, _over) = (1, Slot * 2.5, Slots()[2]); NameText.Text = NameOf(_over); NameTag.Opacity = 1; Lay(); };
        var all = Islands; Content = null; return all;
    }
    internal FrameworkElement TopPicture(double wide) => _top.Picture(wide);

    private Popups? _popups;
    private void SetPopups() => _popups?.Run(Taskbar.Replaced && Theme.Now.Popups);
    public static void Popups(bool on) { Theme.Set(p => p.Popups = on); _running?.SetPopups(); }

    private bool _signal;
    private void SetStartKey() => WinKey.Run(_signal && Taskbar.Replaced && Theme.Now.StartKey);
    public static void StartKey(bool on) { Theme.Set(p => p.StartKey = on); _running?.SetStartKey(); }

    private void ShowUnread() => _top.BellDot.Visibility = _notices.Unread ? Visibility.Visible : Visibility.Collapsed;

    private void Resize() => Islands.LayoutTransform = new ScaleTransform(Theme.Scale, Theme.Scale);
    private void OnApps(object? s, System.Collections.Specialized.NotifyCollectionChangedEventArgs e) => Dispatcher.BeginInvoke(() => { Room(); if (_bottom != 0) Lie(); Run(); }, DispatcherPriority.Loaded);
    /// <summary>Lets every dock look again: something else opened or closed.</summary>
    private void Stir() { foreach (var b in All) b.Run(); }

    /// <summary>Asks Windows for a shortcut that no other program holds.</summary>
    private void SetSearchKeys()
    {
        foreach (var (name, keys) in new (string, uint)[] { ("Alt+Space", 1), ("Ctrl+Space", 2), ("Ctrl+Shift+Space", 6) })
            if (Native.RegisterHotKey(_handle, 1, keys | 0x4000, 0x20)) { _searchKeys = name; break; }
        _top.SearchButton.ToolTip = _searchKeys.Length > 0 ? $"Search ({_searchKeys})" : "Search";
    }

    protected override void OnClosed(EventArgs e)
    {
        _tick.Stop(); _edge.Stop(); _apps.Items.CollectionChanged -= OnApps; if (_runs) CompositionTarget.Rendering -= OnDockFrame;
        Taskbar.Changed -= Dock; Theme.SizeChanged -= OnSize; Handles.Remove(_handle);
        _top.Close();
        if (First)
        {
            foreach (var (_, bar) in _others) bar.Close();
            _others.Clear();
            WinKey.Run(false); _popups?.Run(false); Taskbar.Changed -= SetStartKey; Taskbar.Changed -= SetPopups;
            Tray.Stop();
            Taskbar.Release();
        }
        foreach (var h in _hooks) Native.UnhookWinEvent(h);
        var d = Data(); Native.SHAppBarMessage(1, ref d); // gives the reserved space back
        if (!First) { base.OnClosed(e); return; }
        Native.UnregisterHotKey(_handle, 1); Native.UnregisterHotKey(_handle, 2);
        _keys?.Stop(); _search.Close(); _quick.Close(); _calendar.Close(); _tray.Close(); _options.Close(); _start.Close(); _notices.Close(); _monitor.Close(); _welcome?.Close(); _preview.Close();
        base.OnClosed(e);
    }

    // ---- place on the screen ----

    private Native.APPBARDATA Data() => new() { Size = Marshal.SizeOf<Native.APPBARDATA>(), Hwnd = _handle };

    /// <summary>
    /// Reserves a strip at the bottom of its screen, the way the taskbar does, unless windows may reach behind it. Beside the taskbar the bar sits above it.
    /// In its place the bar goes to the very bottom, and reserves only what the hidden taskbar doesn't already.
    /// </summary>
    private int _bottom;
    private void Dock()
    {
        int height = (int)Math.Round(BarHeight * VisualTreeHelper.GetDpi(this).DpiScaleY);
        if (First) _screen = Native.PrimaryMonitor();
        var screen = _screen;
        var d = Data(); d.Edge = 3; d.Rect = screen;
        d.Rect.Top = d.Rect.Bottom - height;
        Native.SHAppBarMessage(2, ref d);
        int bottom = Taskbar.Replaced ? screen.Bottom : d.Rect.Bottom;
        _bottom = bottom;
        d.Rect.Top = GivesRoom ? d.Rect.Bottom : Math.Min(bottom - height, d.Rect.Bottom); // one that hides or floats keeps nothing free
        Native.SHAppBarMessage(3, ref d);
        if (GivesRoom && Taskbar.Replaced) Dispatcher.BeginInvoke(_main.OpenRoom, DispatcherPriority.Background);
        Room(); _lies = default; Lie();
        Dispatcher.BeginInvoke(AppIsland.Update, DispatcherPriority.Loaded);
        _top.Dock();
    }

    private IntPtr OnMessage(IntPtr h, int msg, IntPtr w, IntPtr l, ref bool handled)
    {
        if (msg == 0x21) { handled = true; return new IntPtr(3); } // pressed: take the click, never the focus, not even from our own panels
        if (msg == _message && w.ToInt64() == 1) Dispatcher.BeginInvoke(Dock);
        else if (msg == _message && w.ToInt64() == 2) { _told = l != IntPtr.Zero && Screens.Same(Screens.Of(Native.GetForegroundWindow()), _screen); _main.LookCovered(); } // a full-screen program came or went
        else if (msg == _explorerStarted && Environment.TickCount64 - Tray.Asked > 3000) Dispatcher.BeginInvoke(() => { var d = Data(); d.Callback = _message; Native.SHAppBarMessage(0, ref d); Taskbar.Keep(); Dock(); _top.Again(); }); // Explorer began anew and forgot us
        else if (msg == 0x218 && First) _popups?.Power(w, l);
        else if (msg == 0x312) { if (_popups?.Key(w.ToInt32()) == true) { } else if (w.ToInt64() == 2) Active().OnStart(this, new RoutedEventArgs()); else Active().OnSearch(this, new RoutedEventArgs()); }
        else if (msg == _shellHook && w.ToInt64() == 0x8006) { if (_apps.Flash(l) is { } caller) foreach (var b in All) if (b.SlotOf(caller) is { } slot) b.Hop(slot, 3); }
        else if (msg == 0x7E) Dispatcher.BeginInvoke(() => { if (First) { Glass.Refresh(); Spread(); Taskbar.Keep(); } Dock(); }); // screen size changed
        return IntPtr.Zero;
    }

    protected override void OnDpiChanged(DpiScale a, DpiScale b) { base.OnDpiChanged(a, b); Dispatcher.BeginInvoke(Dock); }

    // ---- what it shows ----

    private void Tick()
    {
        Spread(); WinKey.Beat = Environment.TickCount64;
        Taskbar.Keep();
        OpenRoom(); // Windows counts again now and then
        LookCovered();
        _popups?.Tick();
        if (++_seconds % 2 == 0) UpdateStatus();
        if (_seconds % 3 == 0) { _apps.Refresh(); LookAtBin(); }
        if (_seconds % 4 == 0) Tray.Refresh();
        if (_seconds % 10 == 0) { Glass.Refresh(); Packs.NewDay(); }
        bool covered = All.Any(b => b._covered);
        Ornament.Quiet = covered || All.All(b => b._away) || Updates.Idle > 240 || Native.GetSystemPowerStatus(out var power) && power.Saver == 1;
        Updates.Tick(!covered && !AnyUp);
    }

    private void UpdateStatus()
    {
        var (wifi, cable) = Machine.Network(); var net = Glyphs.Get(wifi ? "Wifi" : cable ? "Cable" : "Offline");
        var sound = Audio.Read() is var (level, muted) ? Glyphs.Volume(level, muted) : Glyphs.Get("Mute");
        var battery = Machine.Battery();
        foreach (var b in All)
        {
            var t = b._top; t.NetIcon.Data = net; t.VolIcon.Data = sound;
            t.BatteryBox.Visibility = battery == null ? Visibility.Collapsed : Visibility.Visible;
            if (battery is not var (percent, charging)) continue;
            t.BatteryText.Text = percent + "%"; t.BatteryIcon.Data = Glyphs.Battery(percent, charging); t.BatteryBox.ToolTip = charging ? "Charging" : "Battery";
        }
    }

    // ---- what it does ----

    /// <summary>The bar on the screen that is in use.</summary>
    private BarWindow Active() { var here = Screens.Of(Native.GetForegroundWindow()); return All.FirstOrDefault(b => Screens.Same(b._screen, here), this); }

    private void OpenMonitor() { Only(_monitor); _monitor.Toggle(_top.Bounds(_top.PartsBox.Children.OfType<Meter>().FirstOrDefault() ?? (FrameworkElement)_top.StatusButton)); }

    private PanelWindow[] Panels => new PanelWindow[] { _tray, _search, _quick, _calendar, _options, _start, _notices, _monitor };
    /// <summary>One panel at a time.</summary>
    private void Only(PanelWindow? panel)
    {
        _preview.Dismiss(); Menus.Close();
        foreach (var p in Panels) if (p != panel) p.Dismiss(false);
        _main.Stir();
    }
    /// <summary>Where new notifications go: below the line at the top, and beside a panel that is open there.</summary>
    private (double Down, double In) Corner()
    {
        double down = _top.Shown ? TopWindow.Depth + 10 : 16, side = 16, wide = _screen.Width / VisualTreeHelper.GetDpi(_top).DpiScaleX;
        foreach (var p in Panels) if (p.Hangs is { } r && r.Right > wide - 16 - 380 && r.Left > 420 && r.Left < wide) side = Math.Max(side, wide - r.Left + 12);
        return (down, side);
    }
    internal bool AnyUp => Panels.Any(p => p.IsUp) || Menus.IsOpen;

    private Spot Bounds(FrameworkElement e)
    {
        var s = VisualTreeHelper.GetDpi(this);
        Point a = e.PointToScreen(new Point(0, 0)), b = e.PointToScreen(new Point(e.ActualWidth, e.ActualHeight));
        return new Spot(new Rect(a.X / s.DpiScaleX, a.Y / s.DpiScaleY - _slide.Y, (b.X - a.X) / s.DpiScaleX, (b.Y - a.Y) / s.DpiScaleY), _screen);
    }

    private void OnSearch(object sender, RoutedEventArgs e) { Only(_search); _search.Toggle(Bounds(Row)); }
    internal void OpenSearch() => OnSearch(this, new RoutedEventArgs());
    internal string FrontName => _apps.Front(_screen)?.Name ?? "Desktop";
    internal void OnlyMenus() => Only(null);
    internal IEnumerable<Line> OwnMenu() => Menus.ForLogo(BarMenu(), ShowDesktop);
    internal void OpenQuick() { Only(_quick); _quick.Toggle(_top.Bounds(_top.StatusButton)); }
    internal void OpenCalendar() { Only(_calendar); _calendar.Toggle(_top.Bounds(_top.ClockButton)); }
    internal void OpenTray() { Only(_tray); _tray.Toggle(_top.Bounds(_top.TrayMore)); }

    // ---- what Windows itself offers, by its own shortcuts ----

    /// <summary>Win and another key.</summary>
    internal static void Win(byte key)
    {
        const byte win = 0x5B; const uint up = 2, extended = 1;
        keybd_event(win, 0, extended, WinKey.Mine);
        uint kind = key is >= 0x25 and <= 0x28 ? extended : 0; // the arrows, not those of the number pad
        keybd_event(key, 0, kind, WinKey.Mine); keybd_event(key, 0, kind | up, WinKey.Mine);
        keybd_event(win, 0, extended | up, WinKey.Mine);
    }
    private void OpenOptions(int tab) { Only(_options); _options.Open(tab, Bounds(Row)); }
    public void Welcome() { _welcome = new WelcomePanel(() => OpenOptions(OptionsPanel.PacksTab)); _welcome.Toggle(Bounds(Row)); }
    private void OnStart(object sender, RoutedEventArgs e) { Only(_start); _start.Toggle(Bounds(Row)); }
    private void OnStartMenu(object sender, MouseButtonEventArgs e) { e.Handled = true; Only(null); Menus.Open(Menus.ForStart(() => Win((byte)'R')), StartButton); }
    internal void OpenNotices() { Only(_notices); _notices.Toggle(_top.Bounds(_top.BellButton)); }
    internal void ShowDesktop() { Only(null); Win((byte)'D'); }

    internal void OnStatusWheel(object sender, MouseWheelEventArgs e)
    {
        if (Audio.Read() is not var (level, muted)) return;
        if (muted && e.Delta > 0) Audio.Mute(false);
        Audio.Set(level + Math.Sign(e.Delta) * 2); UpdateStatus(); e.Handled = true;
    }

    // ---- programs ----

    private AppItem? _held; private double _heldAt; private bool _dragged;
    private void OnAppGrab(object sender, MouseButtonEventArgs e) { _held = (AppItem)((Button)sender).DataContext; _heldAt = e.GetPosition(Apps).X; _dragged = false; }
    private void OnAppDrop(object sender, MouseButtonEventArgs e) => _held = null;
    /// <summary>Pinned programs change places while one of them is dragged past the others.</summary>
    private void OnAppDrag(object sender, MouseEventArgs e)
    {
        if (_held is not { Pinned: true } item || e.LeftButton != MouseButtonState.Pressed) return;
        double x = e.GetPosition(Apps).X;
        if (!_dragged && Math.Abs(x - _heldAt) < 10) return;
        _dragged = true; _preview.Dismiss();
        _apps.Reorder(item, (int)(x / Slot));
    }
    /// <summary>A program that has just been started grows into the bar.</summary>
    private void OnAppNew(object sender, RoutedEventArgs e)
    {
        var b = (FrameworkElement)sender;
        if (!Motion.On || _dragged || Environment.TickCount64 - _born < 3000 || b.DataContext is not AppItem { Pinned: false }) return;
        var grow = new System.Windows.Media.Animation.DoubleAnimation(0, Slot, TimeSpan.FromMilliseconds(220 * Theme.Time)) { EasingFunction = new System.Windows.Media.Animation.CubicEase(), FillBehavior = System.Windows.Media.Animation.FillBehavior.Stop };
        b.BeginAnimation(WidthProperty, grow);
    }

    private void OnApp(object sender, RoutedEventArgs e)
    {
        if (_dragged) { _dragged = false; return; }
        var button = (Button)sender; var app = (AppItem)button.DataContext;
        _preview.Leave(app); _preview.Dismiss();
        if (app.Windows.Count == 0) { Shell.Open(app.Target); if (SlotOf(app) is { } slot) Hop(slot, 12, () => !app.Running); }
        else if (app.Windows.Count > 1) Menus.Open(Menus.Windows(app), button);
        else if (app.Windows[0] == Native.GetForegroundWindow()) Shell.Minimise(app.Windows[0]);
        else Shell.Show(app.Windows[0]);
    }

    private void OnAppEnter(object sender, MouseEventArgs e) { Over((Button)sender); if (!AnyUp) _preview.Hover((AppItem)((Button)sender).DataContext, (Button)sender); }
    private void OnAppLeave(object sender, MouseEventArgs e) => _preview.Leave((AppItem)((Button)sender).DataContext);
    private void OnAppMouseDown(object sender, MouseButtonEventArgs e) { if (e.ChangedButton == MouseButton.Middle) Shell.Open(((AppItem)((Button)sender).DataContext).Target); }
    private void OnAppMenu(object sender, MouseButtonEventArgs e) { e.Handled = true; _preview.Dismiss(); var b = (Button)sender; AppMenu(b, (AppItem)b.DataContext); }

    private void AppMenu(FrameworkElement at, AppItem app) => Menus.Open(Menus.ForApp(app, () => _apps.TogglePin(app)), at);
    internal void OnBarMenu(object sender, MouseButtonEventArgs e) => Menus.Open(BarMenu(), Row);
    private Line[] BarMenu() => Menus.ForBar(_main._searchKeys, () => OnSearch(this, new RoutedEventArgs()), OpenOptions, OpenMonitor, ((App)Application.Current).Quit);

}
