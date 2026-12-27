using System.Diagnostics;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;

namespace Clearbar;

/// <summary>The last minute of something, as a line with light below it.</summary>
internal sealed class Chart : FrameworkElement
{
    public const int Points = 60;
    private readonly List<double> _values = new();
    /// <summary>The value at the top edge. 0: whatever was the most in this minute.</summary>
    public double Top { get; set; } = 100;
    public double Least { get; set; } = 1;
    public void Add(double v) { _values.Add(v); if (_values.Count > Points) _values.RemoveAt(0); InvalidateVisual(); }
    public void Clear() { _values.Clear(); InvalidateVisual(); }

    protected override void OnRender(DrawingContext d)
    {
        double w = ActualWidth, h = ActualHeight; if (_values.Count < 2 || w < 4 || h < 4) return;
        double top = Top > 0 ? Top : Math.Max(Least, _values.Max() * 1.15), step = w / (Points - 1), x0 = w - (_values.Count - 1) * step;
        Point At(int i) => new(x0 + i * step, 1 + (h - 2) * (1 - Math.Clamp(_values[i] / top, 0, 1)));
        StreamGeometry Shape(bool closed)
        {
            var g = new StreamGeometry();
            using (var c = g.Open()) { c.BeginFigure(closed ? new Point(x0, h) : At(0), closed, closed); for (int i = closed ? 0 : 1; i < _values.Count; i++) c.LineTo(At(i), true, true); if (closed) c.LineTo(new Point(w, h), true, true); }
            g.Freeze(); return g;
        }
        var line = (Brush)FindResource("Accent");
        d.PushOpacity(0.16); d.DrawGeometry(line, null, Shape(true)); d.Pop();
        d.DrawGeometry(null, new Pen(line, 1.6) { LineJoin = PenLineJoin.Round, StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round }, Shape(false));
    }
}

/// <summary>How busy the computer is, and with what.</summary>
public sealed class MonitorPanel : PanelWindow
{
    private sealed class Card
    {
        public readonly TextBlock Value = new() { FontSize = 21, FontWeight = FontWeights.SemiBold }, More = new() { FontSize = 12, TextTrimming = TextTrimming.CharacterEllipsis };
        public readonly Chart Chart = new() { Height = 40, Margin = new Thickness(0, 8, 0, 0) };
        public readonly Border Box;
        public Card(string name, double top, double least)
        {
            Chart.Top = top; Chart.Least = least; Value.SetResourceReference(TextBlock.FontFamilyProperty, "Big"); More.SetResourceReference(TextBlock.ForegroundProperty, "Quiet");
            var title = new TextBlock { Text = name, FontSize = 12.5, VerticalAlignment = VerticalAlignment.Center }; title.SetResourceReference(TextBlock.ForegroundProperty, "Quiet"); DockPanel.SetDock(Value, Dock.Right);
            Box = new Border { CornerRadius = new CornerRadius(18), Margin = new Thickness(4), Padding = new Thickness(15, 10, 15, 13), Child = new StackPanel { Children = { new DockPanel { Children = { Value, title } }, More, Chart } } }; Box.SetResourceReference(Border.BackgroundProperty, "Tile");
        }
    }

    private readonly Card _cpu = new("Processor", 100, 1), _memory = new("Memory", 100, 1), _disk = new("Disk", 100, 1), _net = new("Network", 0, 100_000), _gpu = new("Graphics", 100, 1);
    private readonly StackPanel _list = new(); private readonly TextBlock _foot = new() { FontSize = 12, VerticalAlignment = VerticalAlignment.Center };
    private readonly Button _byCpu, _byMemory; private bool _memoryFirst, _sample; private int _turn;

    public MonitorPanel()
    {
        Title = "clearbar monitor"; Width = 496; Height = 800;
        var cards = new UniformGrid { Columns = 2, Margin = new Thickness(-4, -4, -4, 0), Children = { _cpu.Box, _memory.Box, _disk.Box, _net.Box } };
        _gpu.Box.Margin = new Thickness(0, 4, 0, 0); _gpu.Chart.Height = 26;
        _byCpu = Choice("Processor", () => Sort(false)); _byMemory = Choice("Memory", () => Sort(true));
        var head = new DockPanel { Margin = new Thickness(4, 14, 0, 6) }; DockPanel.SetDock(_byMemory, Dock.Right); DockPanel.SetDock(_byCpu, Dock.Right);
        head.Children.Add(_byMemory); head.Children.Add(_byCpu); head.Children.Add(new TextBlock { Text = "Sort by", Style = Of("Heading"), VerticalAlignment = VerticalAlignment.Center });
        _foot.SetResourceReference(TextBlock.ForegroundProperty, "Quiet");
        var full = Choice("Task Manager", () => { Dismiss(false); Shell.Open("taskmgr.exe"); }); DockPanel.SetDock(full, Dock.Right); full.Background = Paint("Tile");
        var foot = new DockPanel { Margin = new Thickness(6, 10, 0, 0), Children = { full, _foot } };
        Content = new GlassPanel { Radius = new CornerRadius(26), Margin = new Thickness(Air), Padding = new Thickness(18), VerticalAlignment = VerticalAlignment.Bottom, Content = new StackPanel { Children = { cards, _gpu.Box, head, _list, foot } } };
        Sort(false);
    }

    private static Style Of(string key) => (Style)Application.Current.FindResource(key);
    private static Brush Paint(string key) => (Brush)Application.Current.FindResource(key);
    private static Button Choice(string text, Action act) { var b = new Button { Style = Of("Press"), Height = 30, Padding = new Thickness(12, 0, 12, 0), Margin = new Thickness(4, 0, 0, 0), Content = new TextBlock { Text = text, FontSize = 12.5 } }; AutomationProperties.SetName(b, text); b.Click += (_, _) => act(); return b; }
    private void Sort(bool memory) { _memoryFirst = memory; _byMemory.Background = memory ? Paint("Hover") : Brushes.Transparent; _byCpu.Background = memory ? Brushes.Transparent : Paint("Hover"); if (_last != null) FillPrograms(_last.Programs); }

    protected override Point Place(Rect island) => new(island.Right - Width + Air, island.Top - 12 + Air - Height);
    protected override void Warm() => Show(new Reading(0, 0, 0, 1, 0, 0, 0, 0, 0, 0, new()));
    protected override void Opening() { foreach (var c in new[] { _cpu, _memory, _disk, _net, _gpu }) c.Chart.Clear(); Watch(); }

    /// <summary>Once a second for as long as the page is open, away from the thread that draws.</summary>
    private async void Watch()
    {
        int turn = ++_turn; await Task.Run(Vitals.Whole); await Task.Delay(350); // speeds need two looks
        do { var r = await Task.Run(Vitals.Whole); if (turn != _turn) return; if (!Menus.IsOpen) Show(r); await Task.Delay(1000); } while (turn == _turn && IsUp);
        if (turn == _turn) await Task.Run(Vitals.Rest);
    }

    internal void Sample()
    {
        _sample = true; var random = new Random(4); double wave = 0; var none = new List<Busy>(); const double gb = 1L << 30;
        for (int i = 0; i < Chart.Points; i++) { wave += 0.23; double v = 22 + 13 * Math.Sin(wave) + random.Next(9); Show(new Reading(v, 3.42, 9.8 * gb, 16 * gb, Math.Max(0, 14 * Math.Sin(wave * 1.7) + random.Next(8)), 6_200_000, 2_600_000 + 1_900_000 * Math.Sin(wave * 0.8), 240_000, 8 + random.Next(9), 214, none)); }
        string w = Environment.ExpandEnvironmentVariables("%windir%"); FillPrograms(new() { new($@"{w}\System32\WindowsPowerShell\v1.0\powershell.exe", "", "Windows PowerShell", new() { 1 }, 11.4, 412L << 20), new($@"{w}\explorer.exe", "", "Windows Explorer", new() { 2, 3 }, 4.2, 268L << 20), new($@"{w}\System32\notepad.exe", "", "Notepad", new() { 4 }, 1.6, 96L << 20), new($@"{w}\System32\cmd.exe", "", "Command Prompt", new() { 5 }, 0.3, 12L << 20) });
    }

    private Reading? _last;
    private void Show(Reading r)
    {
        const double gb = 1L << 30;
        _last = r;
        Put(_cpu, $"{r.Cpu:0}%", r.GHz > 0 ? $"{r.GHz:0.0} GHz" : " ", r.Cpu); Put(_memory, $"{100 * r.MemoryUsed / r.MemoryAll:0}%", $"{r.MemoryUsed / gb:0.0} of {r.MemoryAll / gb:0.0} GB", 100 * r.MemoryUsed / r.MemoryAll);
        Put(_disk, $"{r.Disk:0}%", Speed(r.DiskSpeed), r.Disk); Put(_net, Bits(r.Down), $"Sending {Bits(r.Up)}", r.Down);
        _gpu.Box.Visibility = r.Gpu < 0 ? Visibility.Collapsed : Visibility.Visible; Put(_gpu, $"{Math.Max(0, r.Gpu):0}%", null, r.Gpu);
        var up = TimeSpan.FromMilliseconds(Environment.TickCount64); _foot.Text = $"{r.Processes} processes, on for {(up.TotalDays >= 1 ? $"{(int)up.TotalDays} d {up.Hours} h" : $"{up.Hours} h {up.Minutes} min")}"; if (_sample) _foot.Text = "214 processes, on for 3 h 20 min";
        FillPrograms(r.Programs);
    }
    private static void Put(Card c, string value, string? more, double v) { c.Value.Text = value; c.More.Text = more ?? ""; c.More.Visibility = more == null ? Visibility.Collapsed : Visibility.Visible; c.Chart.Add(v); }
    private static string Speed(double b) => b >= 1e6 ? $"{b / 1e6:0.0} MB/s" : $"{b / 1e3:0} KB/s";
    private static string Bits(double b) => b * 8 >= 1e6 ? $"{b * 8 / 1e6:0.0} Mbit/s" : $"{b * 8 / 1e3:0} Kbit/s";
    private static string Size(long b) => b >= 1L << 30 ? $"{b / (double)(1L << 30):0.0} GB" : $"{b / (double)(1L << 20):0} MB";

    private void FillPrograms(List<Busy> all)
    {
        var most = (_memoryFirst ? all.OrderByDescending(p => p.Memory) : all.OrderByDescending(p => Math.Round(p.Cpu, 1)).ThenByDescending(p => p.Memory)).Take(5).ToList();
        while (_list.Children.Count > most.Count) _list.Children.RemoveAt(_list.Children.Count - 1);
        while (_list.Children.Count < most.Count) _list.Children.Add(new Row(this));
        for (int i = 0; i < most.Count; i++) ((Row)_list.Children[i]).Put(most[i]); // rows stay, so that a click is never lost
    }

    /// <summary>One program. A click shows what can be done with it.</summary>
    private sealed class Row : Button
    {
        private readonly Image _icon = new() { Width = 22, Height = 22 };
        private readonly Viewbox _plain = new() { Width = 19, Height = 19, Opacity = 0.7, Child = new System.Windows.Shapes.Path { Data = Glyphs.Get("TaskManager"), Style = Of("Line") } }; // for those without an icon
        private readonly TextBlock _name = new() { TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
        private readonly TextBlock _cpu = new() { Width = 62, TextAlignment = TextAlignment.Right, VerticalAlignment = VerticalAlignment.Center }, _memory = new() { Width = 78, TextAlignment = TextAlignment.Right, VerticalAlignment = VerticalAlignment.Center };
        private Busy? _now;

        public Row(MonitorPanel panel)
        {
            Style = Of("Press"); Height = 40; Padding = new Thickness(10, 0, 10, 0); HorizontalContentAlignment = HorizontalAlignment.Stretch; _memory.SetResourceReference(TextBlock.ForegroundProperty, "Quiet");
            DockPanel.SetDock(_memory, Dock.Right); DockPanel.SetDock(_cpu, Dock.Right); Content = new DockPanel { Children = { new Grid { Width = 22, Margin = new Thickness(0, 0, 13, 0), Children = { _plain, _icon } }, _memory, _cpu, _name } };
            Click += (_, _) => { if (_now is { } p) Menus.Open(Choices(p, panel), this, 4); };
        }

        public void Put(Busy p)
        {
            if (_now?.Path != p.Path || _now.Image != p.Image) { _icon.Source = p.Path.Length > 0 ? Icons.Get(p.Path) : null; _plain.Visibility = _icon.Source == null ? Visibility.Visible : Visibility.Hidden; _name.Text = p.Name; }
            _now = p; _cpu.Text = $"{p.Cpu:0.0}%"; _memory.Text = Size(p.Memory); AutomationProperties.SetName(this, $"{p.Name}, {_cpu.Text}, {_memory.Text}");
        }

        private static IEnumerable<Line> Choices(Busy p, MonitorPanel panel)
        {
            if (p.Path.Length > 0) yield return new Line("Open file location", "Folder", () => { panel.Dismiss(false); Shell.Reveal(p.Path); });
            // Without these Windows itself does not work, and most of them it would refuse anyway.
            bool windows = p.Path.Length == 0 || p.Path.StartsWith(Environment.GetFolderPath(Environment.SpecialFolder.Windows), StringComparison.OrdinalIgnoreCase) && !Path.GetFileName(p.Path).Equals("notepad.exe", StringComparison.OrdinalIgnoreCase);
            if (windows || p.Ids.Contains(Environment.ProcessId)) { if (p.Path.Length == 0) yield return new Line("Windows component", "Info"); yield break; }
            var open = Windows(p);
            if (open.Count > 0) yield return new Line("Close", "Close", () => { foreach (var h in open) Shell.Close(h); }); // it can still ask about unsaved work
            yield return new Line("End task without saving", "Power", () => Task.Run(() => { foreach (var id in p.Ids) try { using var x = Process.GetProcessById(id); if (string.Equals(Native.Program((uint)id).Path, p.Path, StringComparison.OrdinalIgnoreCase)) x.Kill(); } catch (Exception e) when (e is ArgumentException or InvalidOperationException or System.ComponentModel.Win32Exception) { /* gone, or not ours to end */ } }));
        }
        private static List<IntPtr> Windows(Busy p) { var all = new List<IntPtr>(); Native.EnumWindows((h, _) => { Native.GetWindowThreadProcessId(h, out var id); if (p.Ids.Contains((int)id) && AppList.IsAppWindow(h)) all.Add(h); return true; }, IntPtr.Zero); return all; }
    }
}
