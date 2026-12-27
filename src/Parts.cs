using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>Small extras for the bar, each switched on by itself under Components.</summary>
internal static class Parts
{
    public static readonly (string Id, string Name, string About, string Icon)[] All =
    {
        ("meter", "System monitor", "Shows CPU and memory usage. Select it for details.", "TaskManager"),
        ("timer", "Focus timer", "Select to start. Right-click to set the duration.", "Clock")
    };
    public static bool Has(string id) => Theme.Now.Parts.Contains(id);
    public static event Action? Changed;
    public static void Switch(string id, bool on) { Theme.Set(p => { p.Parts.Remove(id); if (on) p.Parts.Add(id); }); Changed?.Invoke(); }

    public static FrameworkElement Make(string id) => id == "meter" ? new Meter() : new FocusTimer();
}

/// <summary>Processor and memory, in numbers. A click opens the whole page.</summary>
internal sealed class Meter : Button
{
    public static Action<Meter> Page { get; set; } = _ => { };
    private readonly TextBlock _cpu, _memory;
    private readonly DispatcherTimer _timer = new() { Interval = TimeSpan.FromSeconds(2) };

    public Meter()
    {
        SetResourceReference(StyleProperty, "TopItem");
        System.Windows.Automation.AutomationProperties.SetName(this, "System monitor");
        var line = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center }; _cpu = One("CPU", line); _memory = One("RAM", line); Content = line;
        Click += (_, _) => Page(this);
        _timer.Tick += (_, _) => Read(); Loaded += (_, _) => { Read(); _timer.Start(); }; Unloaded += (_, _) => _timer.Stop();
    }

    private static TextBlock One(string name, StackPanel to)
    {
        var title = new TextBlock { Text = name, FontSize = 11, Margin = new Thickness(to.Children.Count == 0 ? 0 : 7, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center }; title.SetResourceReference(TextBlock.ForegroundProperty, "Quiet");
        var text = new TextBlock { MinWidth = 31, FontSize = 12, TextAlignment = TextAlignment.Right, VerticalAlignment = VerticalAlignment.Center }; System.Windows.Documents.Typography.SetNumeralAlignment(text, FontNumeralAlignment.Tabular);
        to.Children.Add(title); to.Children.Add(text); return text;
    }

    internal static bool Sample;
    private async void Read()
    {
        if (Ornament.Quiet) return;
        var (cpu, memory) = Sample ? (24, 61) : await Task.Run(Vitals.Quick);
        _cpu.Text = $"{cpu:0}%"; _memory.Text = $"{memory:0}%";
    }
}

/// <summary>Counts down while you concentrate, and calls when the time is over.</summary>
internal sealed class FocusTimer : Button
{
    private readonly TextBlock _text = new() { FontSize = 12, VerticalAlignment = VerticalAlignment.Center };
    private readonly DispatcherTimer _timer = new() { Interval = TimeSpan.FromMilliseconds(500) };
    private DateTime _end; private TimeSpan _left;

    public FocusTimer()
    {
        SetResourceReference(StyleProperty, "TopItem");
        System.Windows.Automation.AutomationProperties.SetName(this, "Focus timer"); ToolTip = "Focus timer";
        var icon = new System.Windows.Shapes.Path { Data = Glyphs.Get("Clock") }; icon.SetResourceReference(StyleProperty, "Line");
        Content = new StackPanel { Orientation = Orientation.Horizontal, Children = { new Viewbox { Width = 14, Child = icon, Margin = new Thickness(0, 0, 6, 0) }, _text } };
        _left = TimeSpan.FromMinutes(Theme.Now.FocusMinutes); Show();
        Click += (_, _) => { if (_timer.IsEnabled) Pause(); else Go(); };
        MouseRightButtonUp += (_, e) => { e.Handled = true; Menus.Open(new[] { 5, 15, 25, 50 }.Select(n => new Line($"{n} min", Run: () => Reset(n), Checked: Theme.Now.FocusMinutes == n)), this); };
        _timer.Tick += (_, _) => Tick();
        Unloaded += (_, _) => _timer.Stop();
    }

    private void Reset(int minutes) { _timer.Stop(); Theme.Set(p => p.FocusMinutes = minutes); _left = TimeSpan.FromMinutes(minutes); Background = Brushes.Transparent; Show(); }
    private void Go() { if (_left <= TimeSpan.Zero) { Reset(Theme.Now.FocusMinutes); return; } _end = DateTime.UtcNow + _left; SetResourceReference(BackgroundProperty, "Tile"); _timer.Start(); }
    private void Pause() { _timer.Stop(); _left = _end - DateTime.UtcNow; Background = Brushes.Transparent; Show(); }
    private void Show() => _text.Text = _left <= TimeSpan.Zero ? "Done" : $"{(int)_left.TotalMinutes}:{_left.Seconds:00}";

    private void Tick()
    {
        _left = _end - DateTime.UtcNow; Show();
        if (_left > TimeSpan.Zero) return;
        _timer.Stop(); System.Media.SystemSounds.Asterisk.Play(); SetResourceReference(BackgroundProperty, "AccentSoft");
    }
}
