using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Media;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>How the clock looks. Each is one of the names in <see cref="ClockFace"/>.</summary>
public sealed class ClockStyle
{
    public string Hours { get; set; } = "Windows";
    public bool Half { get; set; } = true;
    public bool Seconds { get; set; }
    public string Day { get; set; } = "Short";
    public string Date { get; set; } = "Short";
    public bool MonthFirst { get; set; }
    public bool TimeFirst { get; set; }
    public string Font { get; set; } = "Modern";
    public string Weight { get; set; } = "Medium";
    public string Size { get; set; } = "Medium";
    public string Colour { get; set; } = "White";
}

/// <summary>Time and date, the way they were chosen. Keeps itself up to date while it is on show.</summary>
public sealed class ClockFace : ContentControl
{
    public static readonly string[] Hourss = { "Windows", "12", "24" }, Days = { "Off", "Short", "Full" }, Dates = { "Off", "Short", "Long", "Year", "Numbers" },
        Weights = { "Light", "Medium", "Bold" }, Sizes = { "Small", "Medium", "Large" }, Colours = { "White", "Highlight" };
    public static readonly (string Name, string Family)[] Fonts = { ("Modern", "Segoe UI Variable Text, Segoe UI"), ("Technical", "Bahnschrift, Segoe UI"), ("Classic", "Georgia"), ("Code", "Cascadia Mono, Consolas") };

    /// <summary>For pictures: a time that stands still.</summary>
    internal static DateTime? Fixed;
    private static event Action? Restyled;
    /// <summary>Changes the style, here and everywhere it shows.</summary>
    public static void Set(Action<ClockStyle> change) { Theme.Set(p => change(p.Clock)); Restyled?.Invoke(); }

    private readonly TextBlock _time = new() { VerticalAlignment = VerticalAlignment.Center }, _day = new(), _date = new();
    private readonly Run _clock = new(), _seconds = new(), _half = new();
    private readonly DispatcherTimer _next = new(DispatcherPriority.Normal);

    public ClockFace()
    {
        Focusable = false; IsHitTestVisible = false; _time.Inlines.AddRange(new[] { _clock, _seconds, _half });
        System.Windows.Documents.Typography.SetNumeralAlignment(_time, FontNumeralAlignment.Tabular);
        _next.Tick += (_, _) => Tell();
        Loaded += (_, _) => { Restyled += Build; Build(); }; Unloaded += (_, _) => { Restyled -= Build; _next.Stop(); };
        Build();
    }

    private void Build()
    {
        var s = Theme.Now.Clock; double size = s.Size switch { "Small" => 12, "Large" => 15, _ => 13 };
        foreach (var t in new[] { _day, _date, _time }) { (t.Parent as Panel)?.Children.Remove(t); t.VerticalAlignment = VerticalAlignment.Center; t.FontSize = size; t.Margin = default; }
        var weight = s.Weight switch { "Light" => FontWeights.Normal, "Bold" => FontWeights.Bold, _ => FontWeights.SemiBold };
        foreach (var t in new[] { _day, _date, _time }) { t.FontWeight = weight; t.FontFamily = new FontFamily(Fonts.FirstOrDefault(f => f.Name == s.Font, Fonts[0]).Family); t.SetResourceReference(TextBlock.ForegroundProperty, s.Colour == "Highlight" ? "Accent" : "Ink"); }
        bool day = s.Day != "Off", date = s.Date != "Off";
        _day.Visibility = day ? Visibility.Visible : Visibility.Collapsed; _date.Visibility = date ? Visibility.Visible : Visibility.Collapsed;
        var words = new StackPanel { Orientation = Orientation.Horizontal, Children = { _day, _date } }; if (day && date) _day.Margin = new Thickness(0, 0, 5, 0);
        var all = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        all.Children.Add(s.TimeFirst ? _time : words); all.Children.Add(s.TimeFirst ? words : _time);
        if (day || date) (s.TimeFirst ? (FrameworkElement)words : _time).Margin = new Thickness(10, 0, 0, 0);
        Content = all; MinWidth = _wide = 0; Tell();
    }

    private void Tell()
    {
        var s = Theme.Now.Clock; var now = Fixed ?? DateTime.Now; var c = CultureInfo.CurrentCulture; var f = c.DateTimeFormat;
        bool whole = s.Hours == "24" || s.Hours != "12" && f.ShortTimePattern.Contains('H'); var half = now.ToString("tt", c); if (half.Length == 0) half = now.Hour < 12 ? "AM" : "PM";
        _clock.Text = now.ToString(whole ? "HH:mm" : "h:mm", c); _seconds.Text = s.Seconds ? now.ToString(":ss", c) : ""; _half.Text = whole || !s.Half ? "" : " " + half;
        _day.Text = now.ToString(s.Day == "Short" ? "ddd" : "dddd", c);
        _date.Text = DateText(now, s.Date, s.MonthFirst);
        // It may grow with the time but never shrinks again, so that it does not twitch every second.
        if (s.Seconds) { MinWidth = 0; Measure(new Size(double.PositiveInfinity, double.PositiveInfinity)); MinWidth = _wide = Math.Max(_wide, DesiredSize.Width); } else _wide = 0;
        if (Fixed != null || !IsLoaded) return;
        _next.Interval = TimeSpan.FromMilliseconds((s.Seconds ? 1000 - now.Millisecond : 60000 - now.Second * 1000 - now.Millisecond) + 15); _next.Stop(); _next.Start();
    }
    private double _wide;
    public static string DateText(DateTime t, string kind, bool monthFirst) => t.ToString(kind switch { "Short" => monthFirst ? "MMM d" : "d MMM", "Year" => monthFirst ? "MMM d, yyyy" : "d MMM yyyy", "Numbers" => "d", _ => monthFirst ? "MMMM d" : "d MMMM" }, CultureInfo.CurrentCulture);
}
