using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;

namespace Clearbar;

/// <summary>
/// One line across the top of a screen: at the left the menu of clearbar and the name of the program in front there,
/// at the right the status and the clock. Windows end below it.
/// </summary>
public partial class TopWindow : Window
{
    private const double Tall = 28;
    public static double Depth => Tall * Theme.Scale;

    private readonly BarWindow _bar; private IntPtr _handle; private Native.RECT _screen, _kept; private bool _covered, _keeps;

    public TopWindow(BarWindow bar) { InitializeComponent(); _bar = bar; Resize(); }

    public void Open()
    {
        _handle = new WindowInteropHelper(this).EnsureHandle(); const long noActivate = 0x08000000, tool = 0x80;
        Native.SetWindowLong(_handle, -20, new IntPtr(Native.GetWindowLong(_handle, -20).ToInt64() | noActivate | tool)); BarWindow.Handles.Add(_handle);
        HwndSource.FromHwnd(_handle)!.AddHook((IntPtr _, int msg, IntPtr _, IntPtr _, ref bool handled) => { if (msg != 0x21) return IntPtr.Zero; handled = true; return new IntPtr(3); });
        Dock(); Show(); Dock();
    }

    protected override void OnClosed(EventArgs e) { Keep(false); BarWindow.Handles.Remove(_handle); base.OnClosed(e); }
    protected override void OnDpiChanged(DpiScale a, DpiScale b) { base.OnDpiChanged(a, b); Dispatcher.BeginInvoke(Dock); }

    private void Resize() => Root.LayoutTransform = new ScaleTransform(Theme.Scale, Theme.Scale);

    /// <summary>To its place, after the screen or the size has changed.</summary>
    public void Dock()
    {
        if (_handle == IntPtr.Zero) return;
        Resize(); _screen = _bar.Ground;
        Native.SetWindowPos(_handle, new IntPtr(_covered ? 1 : -1), _screen.Left, _screen.Top, _screen.Width, Pixels, 0x10);
        Keep(true); Look();
    }
    private int Pixels => (int)Math.Round(Depth * VisualTreeHelper.GetDpi(this).DpiScaleY);

    /// <summary>Keeps the strip free, so that no title and no icon of the desktop lies below the line.</summary>
    private void Keep(bool on)
    {
        var d = new Native.APPBARDATA { Size = Marshal.SizeOf<Native.APPBARDATA>(), Hwnd = _handle, Edge = 1 };
        if (!on) { if (_keeps) Native.SHAppBarMessage(1, ref d); _keeps = false; _kept = default; return; }
        var want = _screen; want.Bottom = want.Top + Pixels;
        if (_keeps && Screens.Same(want, _kept)) return;
        if (!_keeps) Native.SHAppBarMessage(0, ref d);
        d.Rect = want; Native.SHAppBarMessage(2, ref d); d.Rect.Bottom = d.Rect.Top + want.Height; Native.SHAppBarMessage(3, ref d); (_keeps, _kept) = (true, want);
    }
    /// <summary>Explorer began anew and forgot us.</summary>
    public void Again() { _keeps = false; Dock(); }

    /// <summary>A program fills the screen, or no longer does.</summary>
    public void Cover(bool covered) { if (_covered == covered) return; _covered = covered; Native.SetWindowPos(_handle, new IntPtr(covered ? 1 : -1), 0, 0, 0, 0, 0x13); }
    public bool Shown => !_covered;

    /// <summary>Names the program in front on this screen, whatever is in use on the others.</summary>
    public void Look() { var name = _bar.FrontName; if (AppName.Text != name) AppName.Text = name; }

    private void OnLogo(object sender, RoutedEventArgs e)
    {
        if (Menus.JustClosed(LogoButton) || Menus.IsOpen && Menus.From == LogoButton) { Menus.Close(); return; } // the press that ended here has closed it already
        _bar.OnlyMenus(); Menus.Open(_bar.OwnMenu(), LogoButton);
    }

    /// <summary>Where a panel belongs that opens from here: below.</summary>
    internal Spot Bounds(FrameworkElement e)
    {
        var s = VisualTreeHelper.GetDpi(this); Point a = e.PointToScreen(default);
        return new Spot(new Rect(a.X / s.DpiScaleX, _screen.Top / s.DpiScaleY, e.ActualWidth * Theme.Scale, Depth), _screen, true);
    }

    private void OnClock(object sender, RoutedEventArgs e) => _bar.OpenCalendar();
    private void OnQuick(object sender, RoutedEventArgs e) => _bar.OpenQuick();
    private void OnTray(object sender, RoutedEventArgs e) => _bar.OpenTray();
    private void OnBell(object sender, RoutedEventArgs e) => _bar.OpenNotices();
    private void OnSearch(object sender, RoutedEventArgs e) => _bar.OpenSearch();
    private void OnWheel(object sender, MouseWheelEventArgs e) => _bar.OnStatusWheel(sender, e);
    private void OnMenu(object sender, MouseButtonEventArgs e) { Menus.Open(_bar.OwnMenu(), LogoButton); }

    /// <summary>The top of a made-up screen. For pictures only.</summary>
    internal FrameworkElement Picture(double wide)
    {
        NetIcon.Data = Glyphs.Get("Wifi"); VolIcon.Data = Glyphs.Get("Sound2"); BatteryIcon.Data = Glyphs.Battery(80, false); BatteryText.Text = "80%"; AppName.Text = "Notepad";
        var all = Root; Content = null; all.Width = wide; return all;
    }
}
