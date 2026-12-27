using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>A live picture of another window, drawn by Windows itself into a small window of ours.</summary>
internal sealed class Thumbnail : IDisposable
{
    [StructLayout(LayoutKind.Sequential, Pack = 1)] private struct Properties { public uint Flags; public Native.RECT To, From; public byte Opacity; public int Visible, ClientOnly; }
    [DllImport("dwmapi")] private static extern int DwmRegisterThumbnail(IntPtr to, IntPtr from, out IntPtr id);
    [DllImport("dwmapi")] private static extern int DwmUnregisterThumbnail(IntPtr id);
    [DllImport("dwmapi")] private static extern int DwmUpdateThumbnailProperties(IntPtr id, ref Properties p);
    [DllImport("dwmapi")] private static extern int DwmQueryThumbnailSourceSize(IntPtr id, out Native.SIZE s);
    [DllImport("dwmapi")] private static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern IntPtr CreateWindowExW(uint ex, string cls, string name, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr p);
    [DllImport("user32")] private static extern bool DestroyWindow(IntPtr h);

    private IntPtr _window, _id;
    public Native.SIZE Source { get; private set; }

    /// <summary>Null when Windows has no picture, as for a minimised window.</summary>
    public static Thumbnail? Of(IntPtr source)
    {
        if (Native.IsIconic(source)) return null;
        var t = new Thumbnail();
        // "Static" windows let the mouse through to our panel below, which handles the clicks.
        t._window = CreateWindowExW(0x00200000 | 0x08000000 | 0x80 | 0x8, "Static", "", 0x80000000, 0, 0, 1, 1, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        int round = 2; DwmSetWindowAttribute(t._window, 33, ref round, 4);
        int none = unchecked((int)0xFFFFFFFE); DwmSetWindowAttribute(t._window, 34, ref none, 4);
        if (DwmRegisterThumbnail(t._window, source, out t._id) == 0 && DwmQueryThumbnailSourceSize(t._id, out var size) == 0 && size.W > 0 && size.H > 0) { t.Source = size; return t; }
        t.Dispose();
        return null;
    }

    public void Place(int x, int y, int w, int h, double opacity)
    {
        Native.SetWindowPos(_window, new IntPtr(-1), x, y, w, h, 0x50);
        var p = new Properties { Flags = 1 | 4 | 8, To = new Native.RECT { Right = w, Bottom = h }, Opacity = (byte)Math.Clamp(opacity * 255, 0, 255), Visible = 1 };
        DwmUpdateThumbnailProperties(_id, ref p);
    }

    public void Dispose()
    {
        if (_id != IntPtr.Zero) DwmUnregisterThumbnail(_id);
        if (_window != IntPtr.Zero) DestroyWindow(_window);
        _id = _window = IntPtr.Zero;
    }
}

/// <summary>The windows of one app, live, above its icon. Opens when the mouse rests on the icon and never takes the focus.</summary>
internal sealed class PreviewPanel : Window
{
    private const double Air = 28, PictureHeight = 146;
    private const int Most = 6;
    private readonly StackPanel _row = new() { Orientation = Orientation.Horizontal };
    private readonly GlassPanel _glass;
    private readonly DispatcherTimer _wait = new(), _watch = new() { Interval = TimeSpan.FromMilliseconds(70) };
    private readonly List<(Thumbnail Picture, Border Place)> _pictures = new();
    private AppItem? _app, _next;
    private Rect _icon; private FrameworkElement? _nextIcon; // in pixels
    private Native.RECT _screen;
    private long _left;

    public PreviewPanel()
    {
        Title = "clearbar previews"; ShowInTaskbar = false; Topmost = true;
        ShowActivated = false; UseLayoutRounding = true; WindowStartupLocation = WindowStartupLocation.Manual;
        SetResourceReference(FontFamilyProperty, "Text"); FontSize = 13;
        _glass = new GlassPanel { Radius = new CornerRadius(22), Margin = new Thickness(Air), Padding = new Thickness(7), Content = _row };
        Content = _glass;
        Direct.Make(this, () => _glass, Dismiss);
        _wait.Tick += (_, _) => { _wait.Stop(); if (_next != null && _nextIcon != null) Open(_next, Pixels(_nextIcon)); };
        _watch.Tick += (_, _) => Watch();
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        var h = new WindowInteropHelper(this).Handle;
        Native.SetWindowLong(h, -20, new IntPtr(Native.GetWindowLong(h, -20).ToInt64() | 0x08000000 | 0x80));
        HwndSource.FromHwnd(h)!.AddHook((IntPtr _, int msg, IntPtr _, IntPtr _, ref bool handled) => { if (msg != 0x21) return IntPtr.Zero; handled = true; return new IntPtr(3); });
    }

    /// <summary>The mouse came to rest on an icon. The first preview waits a moment; the next ones follow at once.</summary>
    public void Hover(AppItem app, FrameworkElement icon)
    {
        _next = app; _nextIcon = icon;
        _wait.Stop();
        if (!app.Running) { if (IsVisible) Dismiss(); return; }
        if (IsVisible && !_closing && _app == app) return;
        _wait.Interval = TimeSpan.FromMilliseconds(IsVisible ? 40 : 320);
        _wait.Start();
    }

    public void Leave(AppItem app) { if (_next == app) { _wait.Stop(); _next = null; } }

    public void Dismiss()
    {
        _wait.Stop(); _watch.Stop();
        if (_app != null) _app.PropertyChanged -= OnApp;
        _app = null;
        if (!IsVisible || _closing) return;
        _closing = true;
        _stage?.Out(8 * VisualTreeHelper.GetDpi(this).DpiScaleY, () => { if (!_closing) return; _closing = false; Clear(); Hide(); });
        Follow(300);
    }

    private Stage? _stage;
    private bool _closing;
    private long _until;
    /// <summary>The pictures are windows of their own, so they are moved and faded along with the panel.</summary>
    private void Follow(int milliseconds)
    {
        bool idle = Environment.TickCount64 > _until;
        _until = Environment.TickCount64 + milliseconds;
        Lay();
        if (idle) CompositionTarget.Rendering += OnFrame;
    }
    private void OnFrame(object? s, EventArgs e) { Lay(); if (Environment.TickCount64 > _until) CompositionTarget.Rendering -= OnFrame; }
    private void Lay()
    {
        if (!IsVisible) return;
        foreach (var (picture, place) in _pictures)
        {
            var r = Pixels(place);
            picture.Place((int)Math.Round(r.X), (int)Math.Round(r.Y), (int)Math.Round(r.Width), (int)Math.Round(r.Height), _glass.Shown);
        }
    }

    private void Clear() { foreach (var (p, _) in _pictures) p.Dispose(); _pictures.Clear(); _row.Children.Clear(); }

    private static Rect Pixels(FrameworkElement e) => new(e.PointToScreen(default), e.PointToScreen(new Point(e.ActualWidth, e.ActualHeight)));

    private void OnApp(object? s, PropertyChangedEventArgs e) { if (_app is { Running: true } a) Open(a, _icon); else Dismiss(); }

    private void Open(AppItem app, Rect icon)
    {
        if (!app.Running) { Dismiss(); return; }
        bool fresh = !IsVisible || _closing, moved = !fresh && _app != app, resume = IsVisible && _closing;
        double from = _icon.Left; _closing = false;
        if (_app != app) { if (_app != null) _app.PropertyChanged -= OnApp; app.PropertyChanged += OnApp; _app = app; }
        _icon = icon; _left = 0;
        Clear();
        foreach (var h in app.Windows.Take(Most)) _row.Children.Add(Card(app, h));

        _glass.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        Width = _glass.DesiredSize.Width; Height = _glass.DesiredSize.Height;
        var screen = Screens.At(new Point((icon.Left + icon.Right) / 2, icon.Top));
        if (fresh && !resume || !Screens.Same(screen, _screen)) { _stage?.Blank(); Screens.Bring(this, screen); moved &= Screens.Same(screen, _screen); fresh |= !Screens.Same(screen, _screen); }
        _screen = screen;
        var scale = VisualTreeHelper.GetDpi(this);
        double x = (icon.Left + icon.Right) / 2 / scale.DpiScaleX - Width / 2;
        Left = Math.Clamp(x, screen.Left / scale.DpiScaleX - Air + 8, Math.Max(screen.Left / scale.DpiScaleX - Air + 8, screen.Right / scale.DpiScaleX - Width + Air - 8));
        Top = icon.Top / scale.DpiScaleY - 18 + Air - Height;
        Show();
        UpdateLayout();
        _stage ??= new Stage(this, _glass);
        _stage.At(Left * scale.DpiScaleX, Top * scale.DpiScaleY);
        if (fresh) _stage.In(0, 12 * scale.DpiScaleY, resume);
        else if (moved) _stage.In((icon.Left > from ? -26 : 26) * scale.DpiScaleX, 0, false); // slides over from the last one
        else _stage.In(0, 0, true);
        Follow(300);
        _watch.Start();
    }

    private FrameworkElement Card(AppItem app, IntPtr h)
    {
        var picture = Thumbnail.Of(h);
        double width = picture == null ? 210 : Math.Clamp(PictureHeight * picture.Source.W / picture.Source.H, 130, 280);
        double height = picture == null ? PictureHeight : Math.Min(PictureHeight, width * picture.Source.H / picture.Source.W);
        var title = Native.Text(h); if (title.Length == 0) title = app.Name;

        var place = new Border { Width = width, Height = height, CornerRadius = new CornerRadius(8), VerticalAlignment = VerticalAlignment.Center };
        if (picture != null) _pictures.Add((picture, place));
        else
        {
            place.SetResourceReference(Border.BackgroundProperty, "Tile");
            var note = new TextBlock { Text = "Minimised", FontSize = 12, Margin = new Thickness(0, 10, 0, 0), HorizontalAlignment = HorizontalAlignment.Center };
            note.SetResourceReference(TextBlock.ForegroundProperty, "Quiet");
            place.Child = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Children = { new Image { Source = app.Icon, Width = 46, Height = 46 }, note } };
        }

        var close = new Button { Focusable = false, Width = 28, Height = 28, Style = (Style)FindResource("Press"), Content = new Viewbox { Width = 13, Child = Mark("Close") } };
        AutomationProperties.SetName(close, "Close " + title);
        close.Click += (_, e) => { e.Handled = true; Shell.Close(h); };
        DockPanel.SetDock(close, Dock.Right);
        var head = new DockPanel { Width = Math.Max(width, 130), Height = 30, Margin = new Thickness(0, 0, 0, 6) };
        head.Children.Add(close);
        head.Children.Add(new Image { Source = app.Icon, Width = 18, Height = 18, Margin = new Thickness(3, 0, 8, 0) });
        head.Children.Add(new TextBlock { Text = title, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });

        // The close button may not sit inside another button, so the card is a plain border with its own hover.
        var body = new StackPanel { Children = { head, new Grid { Height = PictureHeight, Children = { place } } } };
        var card = new Border { CornerRadius = new CornerRadius(16), Padding = new Thickness(9, 6, 9, 10), Background = Brushes.Transparent, Cursor = Cursors.Hand, Child = body };
        AutomationProperties.SetName(card, title);
        card.MouseEnter += (_, _) => card.SetResourceReference(Border.BackgroundProperty, "Hover");
        card.MouseLeave += (_, _) => card.Background = Brushes.Transparent;
        card.MouseLeftButtonUp += (_, _) => { Dismiss(); Shell.Show(h); };
        card.MouseDown += (_, e) => { if (e.ChangedButton == MouseButton.Middle) Shell.Close(h); };
        return card;
    }

    private System.Windows.Shapes.Path Mark(string name) => new() { Style = (Style)FindResource("Line"), Data = Glyphs.Get(name) };

    /// <summary>Closes the previews a moment after the mouse has left both the icon and the panel.</summary>
    private void Watch()
    {
        if (!Native.GetCursorPos(out var c)) return;
        var p = new Point(c.X, c.Y);
        var panel = Pixels(_glass);
        var bridge = new Rect(new Point(_icon.Left, panel.Bottom), new Point(_icon.Right, Math.Max(panel.Bottom, _icon.Bottom)));
        if (panel.Contains(p) || bridge.Contains(p)) { _left = 0; return; }
        if (_left == 0) _left = Environment.TickCount64;
        else if (Environment.TickCount64 - _left > 200) Dismiss();
    }

    protected override void OnClosed(EventArgs e) { Dismiss(); base.OnClosed(e); }
}
