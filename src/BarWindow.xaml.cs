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
    private static double BarHeight => 18 + 58 * Theme.Scale; // air around the islands, and the islands
    private readonly AppList _apps = new();
    private readonly SearchPanel _search = new();
    private readonly QuickPanel _quick = new();
    private readonly CalendarPanel _calendar = new();
    private readonly PreviewPanel _preview = new();
    private readonly TrayPanel _tray = new();
    private string _searchKeys = "";
    private readonly DispatcherTimer _tick = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly DispatcherTimer _soon = new() { Interval = TimeSpan.FromMilliseconds(120) };
    private readonly List<IntPtr> _hooks = new();
    private readonly Native.WinEventProc _onWindow; // kept, so that it isn't collected while Windows calls it
    private readonly uint _message = Native.RegisterWindowMessage("clearbar-appbar"), _explorerStarted = Native.RegisterWindowMessage("TaskbarCreated");
    private IntPtr _handle;
    private int _seconds;

    public BarWindow()
    {
        InitializeComponent();
        Apps.ItemsSource = _apps.Items; TrayIcons.ItemsSource = Tray.OnBar;
        Tray.Changed += () => { TrayBox.Visibility = Tray.On ? Visibility.Visible : Visibility.Collapsed; if (!Tray.On) _tray.Dismiss(false); };
        _onWindow = (_, _, h, obj, _, _, _) => { if (obj != 0) return; if (Taskbar.Replaced && h == Taskbar.Window) Taskbar.Keep(); if (!_soon.IsEnabled) _soon.Start(); };
        _soon.Tick += (_, _) => { _soon.Stop(); _apps.Refresh(); };
        _tick.Tick += (_, _) => Tick();
        foreach (var island in new GlassPanel[] { ClockIsland, AppIsland, StatusIsland }) island.MouseRightButtonUp += OnBarMenu;
        _quick.Changed += UpdateStatus;
        _search.Bar = () => _apps.Items;
        Theme.SizeChanged += () => { Resize(); Dock(); };
        Resize();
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
        Dock();
        foreach (var (from, to) in new (uint, uint)[] { (0x3, 0x3), (0x8001, 0x8003), (0x8017, 0x8018) }) // front window; closed, shown, hidden; cloaked
            _hooks.Add(Native.SetWinEventHook(from, to, IntPtr.Zero, _onWindow, 0, 0, 0));
        _apps.Refresh(); UpdateClock(); UpdateStatus();
        _tick.Start();
        SetSearchKeys();
        Taskbar.Bar = _handle;
        Taskbar.Changed += Dock;
        Taskbar.Keep();
        Dispatcher.BeginInvoke(() => { Menus.Prepare(); _search.Prepare(); _quick.Prepare(); _calendar.Prepare(); _tray.Prepare(); if (Theme.Now.TrayIcons) Tray.Start(); }, DispatcherPriority.ApplicationIdle);
    }

    private void Resize() => Islands.LayoutTransform = new ScaleTransform(Theme.Scale, Theme.Scale);

    /// <summary>Asks Windows for a shortcut that no other program holds.</summary>
    private void SetSearchKeys()
    {
        foreach (var (name, keys) in new (string, uint)[] { ("Alt+Space", 1), ("Ctrl+Space", 2), ("Ctrl+Shift+Space", 6) })
            if (Native.RegisterHotKey(_handle, 1, keys | 0x4000, 0x20)) { _searchKeys = name; break; }
        SearchButton.ToolTip = _searchKeys.Length > 0 ? $"Search ({_searchKeys})" : "Search";
    }

    protected override void OnClosed(EventArgs e)
    {
        _tick.Stop();
        Taskbar.Changed -= Dock;
        Tray.Stop();
        Taskbar.Release();
        foreach (var h in _hooks) Native.UnhookWinEvent(h);
        var d = Data(); Native.SHAppBarMessage(1, ref d); // gives the reserved space back
        Native.UnregisterHotKey(_handle, 1);
        _search.Close(); _quick.Close(); _calendar.Close(); _tray.Close(); _preview.Close();
        base.OnClosed(e);
    }

    // ---- place on the screen ----

    private Native.APPBARDATA Data() => new() { Size = Marshal.SizeOf<Native.APPBARDATA>(), Hwnd = _handle };

    /// <summary>
    /// Reserves a strip at the bottom of the main screen, the way the taskbar does. Beside the taskbar the bar sits above it.
    /// In its place the bar goes to the very bottom, and reserves only what the hidden taskbar doesn't already.
    /// </summary>
    private void Dock()
    {
        int height = (int)Math.Round(BarHeight * VisualTreeHelper.GetDpi(this).DpiScaleY);
        var screen = Native.PrimaryMonitor();
        var d = Data(); d.Edge = 3; d.Rect = screen;
        d.Rect.Top = d.Rect.Bottom - height;
        Native.SHAppBarMessage(2, ref d);
        int bottom = Taskbar.Replaced ? screen.Bottom : d.Rect.Bottom;
        d.Rect.Top = Math.Min(bottom - height, d.Rect.Bottom);
        Native.SHAppBarMessage(3, ref d);
        Native.SetWindowPos(_handle, new IntPtr(-1), screen.Left, bottom - height, screen.Width, height, 0x10);
        AppScroll.MaxWidth = Math.Max(200, screen.Width / VisualTreeHelper.GetDpi(this).DpiScaleX / Theme.Scale - 680);
        Dispatcher.BeginInvoke(() => { foreach (var i in new[] { ClockIsland, AppIsland, StatusIsland }) i.Update(); }, DispatcherPriority.Loaded);
    }

    private IntPtr OnMessage(IntPtr h, int msg, IntPtr w, IntPtr l, ref bool handled)
    {
        if (msg == 0x21) { handled = true; return new IntPtr(3); } // pressed: take the click, never the focus, not even from our own panels
        if (msg == _message && w.ToInt64() == 1) Dispatcher.BeginInvoke(Dock);
        else if (msg == _message && w.ToInt64() == 2) // a full-screen program came or went
            Native.SetWindowPos(_handle, new IntPtr(l != IntPtr.Zero ? 1 : -1), 0, 0, 0, 0, 0x13);
        else if (msg == _explorerStarted && Environment.TickCount64 - Tray.Asked > 3000) Dispatcher.BeginInvoke(() => { var d = Data(); d.Callback = _message; Native.SHAppBarMessage(0, ref d); Taskbar.Keep(); Dock(); }); // Explorer began anew and forgot us
        else if (msg == 0x312) OnSearch(this, new RoutedEventArgs());
        else if (msg == 0x7E) Dispatcher.BeginInvoke(() => { Glass.Refresh(); Dock(); }); // screen size changed
        return IntPtr.Zero;
    }

    protected override void OnDpiChanged(DpiScale a, DpiScale b) { base.OnDpiChanged(a, b); Dispatcher.BeginInvoke(Dock); }

    // ---- what it shows ----

    private void Tick()
    {
        UpdateClock();
        Taskbar.Keep();
        if (++_seconds % 2 == 0) UpdateStatus();
        if (_seconds % 3 == 0) _apps.Refresh();
        if (_seconds % 4 == 0) Tray.Refresh();
        if (_seconds % 10 == 0) Glass.Refresh();
    }

    private void UpdateClock()
    {
        var now = DateTime.Now;
        Time.Text = now.ToString("t");
        Day.Text = now.ToString("dddd");
        Date.Text = now.ToString("d MMMM");
    }

    private void UpdateStatus()
    {
        var (wifi, cable) = Machine.Network();
        NetIcon.Data = Glyphs.Get(wifi ? "Wifi" : cable ? "Cable" : "Offline");
        VolIcon.Data = Audio.Read() is var (level, muted) ? Glyphs.Volume(level, muted) : Glyphs.Get("Mute");
        var battery = Machine.Battery();
        BatteryBox.Visibility = battery == null ? Visibility.Collapsed : Visibility.Visible;
        if (battery is var (percent, charging))
        {
            BatteryText.Text = percent + "%";
            BatteryIcon.Data = Glyphs.Battery(percent, charging);
            BatteryBox.ToolTip = charging ? "Charging" : "Battery";
        }
    }

    // ---- what it does ----

    private Rect Bounds(FrameworkElement e)
    {
        var s = VisualTreeHelper.GetDpi(this);
        Point a = e.PointToScreen(new Point(0, 0));
        return new Rect(a.X / s.DpiScaleX, a.Y / s.DpiScaleY, e.ActualWidth * Theme.Scale, e.ActualHeight * Theme.Scale);
    }

    private void OnSearch(object sender, RoutedEventArgs e) { _preview.Dismiss(); _tray.Dismiss(false); _quick.Dismiss(false); _calendar.Dismiss(false); _search.Toggle(Bounds(AppIsland)); }
    private void OnQuick(object sender, RoutedEventArgs e) { _preview.Dismiss(); _tray.Dismiss(false); _search.Dismiss(false); _calendar.Dismiss(false); _quick.Toggle(Bounds(StatusIsland)); }
    private void OnClock(object sender, RoutedEventArgs e) { _preview.Dismiss(); _tray.Dismiss(false); _search.Dismiss(false); _quick.Dismiss(false); _calendar.Toggle(Bounds(ClockIsland)); }

    private void OnTray(object sender, RoutedEventArgs e) { _preview.Dismiss(); _search.Dismiss(false); _quick.Dismiss(false); _calendar.Dismiss(false); _tray.Toggle(Bounds(TrayMore)); }

    private void OnApp(object sender, RoutedEventArgs e)
    {
        var button = (Button)sender; var app = (AppItem)button.DataContext;
        _preview.Leave(app); _preview.Dismiss();
        if (app.Windows.Count == 0) Shell.Open(app.Target);
        else if (app.Windows.Count > 1) Menus.Open(Menus.Windows(app), button);
        else if (app.Windows[0] == Native.GetForegroundWindow()) Shell.Minimise(app.Windows[0]);
        else Shell.Show(app.Windows[0]);
    }

    private void OnAppEnter(object sender, MouseEventArgs e) { if (!_search.IsUp && !_quick.IsUp && !_calendar.IsUp && !_tray.IsUp && !Menus.IsOpen) _preview.Hover((AppItem)((Button)sender).DataContext, (Button)sender); }
    private void OnAppLeave(object sender, MouseEventArgs e) => _preview.Leave((AppItem)((Button)sender).DataContext);
    private void OnAppMouseDown(object sender, MouseButtonEventArgs e) { if (e.ChangedButton == MouseButton.Middle) Shell.Open(((AppItem)((Button)sender).DataContext).Target); }
    private void OnAppMenu(object sender, MouseButtonEventArgs e) { e.Handled = true; _preview.Dismiss(); var b = (Button)sender; AppMenu(b, (AppItem)b.DataContext); }

    private void AppMenu(FrameworkElement at, AppItem app) => Menus.Open(Menus.ForApp(app, () => _apps.TogglePin(app)), at);
    private void OnBarMenu(object sender, MouseButtonEventArgs e) => Menus.Open(Menus.ForBar(_searchKeys, () => OnSearch(this, e), ((App)Application.Current).Quit), (FrameworkElement)sender);

    private void OnAppWheel(object sender, MouseWheelEventArgs e) { AppScroll.ScrollToHorizontalOffset(AppScroll.HorizontalOffset - e.Delta / 2.0); e.Handled = true; }
}
