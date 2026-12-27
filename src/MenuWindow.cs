using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Shapes;
using Path = System.Windows.Shapes.Path;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>
/// The menus. One window for each level, made once and kept, so that a menu is there at once and moves like the panels.
/// They never take the focus; a click elsewhere, Escape or another program coming to the front closes them.
/// </summary>
internal sealed class MenuWindow : Window
{
    [DllImport("user32")] private static extern short GetAsyncKeyState(int key);
    private const double Air = 24;
    private static readonly MenuWindow?[] Levels = new MenuWindow?[4];
    private static readonly DispatcherTimer Watch = new(DispatcherPriority.Input) { Interval = TimeSpan.FromMilliseconds(30) };
    private static readonly DispatcherTimer Rest = new() { Interval = TimeSpan.FromMilliseconds(150) };
    private static Action? _rested;
    private static IntPtr _front;
    private static Native.RECT _screen; // where the menu is
    private static (int, int) _mouse; // where it was when the menu opened: a menu that appears under a resting mouse is no choice
    private static (int, int) Mouse => Native.GetCursorPos(out var p) ? (p.X, p.Y) : default;

    private readonly int _level;
    private readonly StackPanel _rows = new();
    private readonly GlassPanel _glass;
    private readonly Stage _stage;
    private Button? _from; // the line this submenu belongs to
    private bool _up;

    static MenuWindow() { Watch.Tick += (_, _) => Look(); Rest.Tick += (_, _) => { Rest.Stop(); if (Mouse != _mouse) _rested?.Invoke(); }; }

    public static bool IsOpen => Levels[0] is { _up: true };

    /// <summary>Makes the windows ahead of time, out of sight.</summary>
    public static void Prepare(Line[] example) { for (int i = 0; i < 3; i++) { var w = At(i); w.Fill(example); w.UpdateLayout(); w.Dispatcher.BeginInvoke(() => { if (!w._up) w.Hide(); }, DispatcherPriority.ApplicationIdle); } }

    private static MenuWindow At(int level) => Levels[level] ??= new MenuWindow(level);

    private MenuWindow(int level)
    {
        _level = level; Title = "clearbar menu"; ShowInTaskbar = false; ShowActivated = false; Topmost = true; UseLayoutRounding = true;
        WindowStartupLocation = WindowStartupLocation.Manual; Left = Top = -20000;
        SetResourceReference(FontFamilyProperty, "Text"); FontSize = 14;
        _glass = new GlassPanel { Radius = new CornerRadius(18), Margin = new Thickness(Air), Padding = new Thickness(6), Content = _rows };
        Content = _glass;
        Direct.Make(this, () => _glass, CloseAll);
        Width = Height = 100;
        Show();
        var h = new WindowInteropHelper(this).Handle;
        _stage = new Stage(this, _glass);
        Native.SetWindowLong(h, -20, new IntPtr(Native.GetWindowLong(h, -20).ToInt64() | 0x08000000 | 0x80));
        HwndSource.FromHwnd(h)!.AddHook((IntPtr _, int msg, IntPtr _, IntPtr _, ref bool handled) => { if (msg != 0x21) return IntPtr.Zero; handled = true; return new IntPtr(3); });
    }

    /// <summary>A menu taken out of its window. For pictures only.</summary>
    internal static FrameworkElement Picture(IEnumerable<Line> lines) { var w = At(0); w.Fill(lines); Levels[0] = null; w.Content = null; w.Close(); return w._glass; }

    internal static FrameworkElement? From { get; private set; }
    internal static long ClosedAt { get; private set; }
    /// <summary>Centred above something, or below its title in the line at the top of the screen.</summary>
    public static void Open(IEnumerable<Line> lines, FrameworkElement at, double gap)
    {
        Rest.Stop(); From = at;
        for (int i = 1; i < Levels.Length; i++) Levels[i]?.Down();
        _front = Native.GetForegroundWindow(); Native.MousePressed(); _mouse = Mouse;
        Point a = at.PointToScreen(default), b = at.PointToScreen(new Point(at.ActualWidth, at.ActualHeight)); bool below = GetWindow(at) is TopWindow;
        _screen = Screens.At(new Point((a.X + b.X) / 2, a.Y));
        var w = At(0); w.Fill(lines);
        var dpi = Screens.Bring(w, _screen);
        w.Up(below ? a.X / dpi.DpiScaleX - Air : (a.X + b.X) / 2 / dpi.DpiScaleX - w.Width / 2, below ? b.Y / dpi.DpiScaleY + 5 - Air : a.Y / dpi.DpiScaleY - gap - w.Height + Air, 0, below ? -8 : 12);
        Watch.Start();
    }

    public static void CloseAll() { if (IsOpen) ClosedAt = Environment.TickCount64; Watch.Stop(); Rest.Stop(); foreach (var w in Levels) w?.Down(); }

    private void OpenSub(Button row, Line[] lines)
    {
        var w = At(_level + 1);
        if (w._up && w._from == row) return;
        Levels.ElementAtOrDefault(_level + 2)?.Down();
        w.Release(); w.Fill(lines); w._from = row; row.Tag = "open";
        Screens.Bring(w, _screen);
        var dpi = VisualTreeHelper.GetDpi(this); var screen = _screen;
        double left = _glass.PointToScreen(default).X / dpi.DpiScaleX, right = left + _glass.ActualWidth, top = row.PointToScreen(default).Y / dpi.DpiScaleY;
        bool fits = right + 6 + w.Width - 2 * Air <= screen.Right / dpi.DpiScaleX - 8;
        w.Up(fits ? right + 6 - Air : left - 6 - w.Width + Air, top - 6 - Air, fits ? -12 : 12, 0);
    }

    private void Fill(IEnumerable<Line> lines)
    {
        _stage.Blank();
        _rows.Children.Clear();
        foreach (var l in lines) _rows.Children.Add(Row(l));
        _glass.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        Width = _glass.DesiredSize.Width; Height = _glass.DesiredSize.Height;
    }

    private void Up(double x, double y, double dx, double dy)
    {
        var dpi = VisualTreeHelper.GetDpi(this); var s = _screen;
        x = Math.Clamp(x, s.Left / dpi.DpiScaleX + 8 - Air, Math.Max(s.Left / dpi.DpiScaleX + 8 - Air, s.Right / dpi.DpiScaleX - 8 + Air - Width));
        y = Math.Clamp(y, s.Top / dpi.DpiScaleY + 8 - Air, Math.Max(s.Top / dpi.DpiScaleY + 8 - Air, s.Bottom / dpi.DpiScaleY - 8 + Air - Height));
        _up = true; Left = x; Top = y;
        Show();
        Topmost = false; Topmost = true; // above the panel it was opened from
        _stage.At(x * dpi.DpiScaleX, y * dpi.DpiScaleY);
        Dispatcher.BeginInvoke(() => { if (_up) _stage.In(dx * dpi.DpiScaleX, dy * dpi.DpiScaleY, false); }, DispatcherPriority.Input);
    }

    private void Down() { Release(); if (!_up) return; _up = false; _stage.Out(0, () => { if (!_up) Hide(); }); }
    private void Release() { if (_from != null) _from.Tag = null; _from = null; }

    private FrameworkElement Row(Line l)
    {
        if (l.Text.Length == 0) { var rule = new Border { Height = 1, Margin = new Thickness(12, 6, 12, 6) }; rule.SetResourceReference(Border.BackgroundProperty, "Rule"); return rule; }
        var line = new DockPanel { LastChildFill = true };
        var icon = new Border { Width = 18, Margin = new Thickness(0, 0, 12, 0) };
        if (l.Swatch != null) icon.Child = new Ellipse { Width = 14, Height = 14, Fill = l.Swatch };
        else if (l.Icon != null) icon.Child = Mark(l.Icon, 18);
        line.Children.Add(icon);
        if (l.Sub != null) Right(Mark("Right", 12));
        if (l.Checked) { var tick = Mark("Check", 16); ((Path)tick.Child).SetResourceReference(Shape.FillProperty, "Accent"); Right(tick); }
        if (l.Keys is { Length: > 0 }) { var keys = new TextBlock { Text = l.Keys, FontSize = 12, VerticalAlignment = VerticalAlignment.Center }; keys.SetResourceReference(TextBlock.ForegroundProperty, "Quiet"); Right(keys); }
        line.Children.Add(new TextBlock { Text = l.Text, VerticalAlignment = VerticalAlignment.Center });

        var row = new Button { Style = (Style)FindResource("MenuRow"), Content = line };
        AutomationProperties.SetName(row, l.Text);
        AutomationProperties.SetItemStatus(row, l.Checked ? "on" : "");
        row.MouseEnter += (_, _) => { Rest.Stop(); _rested = () => { if (l.Sub != null) OpenSub(row, l.Sub); else Levels.ElementAtOrDefault(_level + 1)?.Down(); }; Rest.Start(); };
        row.Click += (_, _) =>
        {
            Rest.Stop();
            if (l.Sub != null) { OpenSub(row, l.Sub); return; }
            CloseAll();
            if (l.Run is { } run) Dispatcher.BeginInvoke(run, DispatcherPriority.Background);
        };
        return row;

        void Right(FrameworkElement e) { e.Margin = new Thickness(16, 0, 0, 0); DockPanel.SetDock(e, Dock.Right); line.Children.Add(e); }
    }

    private static Viewbox Mark(string name, double size) => new() { Width = size, Child = new Path { Style = (Style)Application.Current.FindResource("Line"), Data = Glyphs.Get(name) } };

    private static void Look()
    {
        bool elsewhere = Native.MousePressed() && Native.GetCursorPos(out var p) && !Levels.Any(w => w is { _up: true } && Direct.Over(w._glass, w._glass.PointFromScreen(new Point(p.X, p.Y))));
        var now = Native.GetForegroundWindow();
        if (elsewhere || GetAsyncKeyState(0x1B) < 0 || (now != _front && now != IntPtr.Zero && HwndSource.FromHwnd(now) == null)) CloseAll();
    }
}
