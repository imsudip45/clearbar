using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;

namespace Clearbar;

/// <summary>What a tile in quick settings can be for. One that opens a list is switched by its round icon.</summary>
public sealed record TileKind(string Id, string Name, string Glyph, bool Lists = false)
{
    public static readonly TileKind[] All =
    {
        new("wifi", "Wi-Fi", "Wifi", true), new("bluetooth", "Bluetooth", "Bluetooth", true), new("sound", "Sound", "Sound", true), new("night", "Night light", "NightLight"),
        new("mic", "Microphone", "Mic"), new("dark", "Dark mode", "Sleep"), new("awake", "Keep awake", "Awake"), new("flight", "Flight mode", "Flight"), new("hide", "Auto-hide", "Down"),
        new("snip", "Screenshot", "Snip"), new("project", "Project screen", "Project"), new("cast", "Cast", "Cast"), new("clipboard", "Clipboard", "Clipboard"), new("emoji", "Emoji", "Emoji"), new("keys", "Keyboard", "Keyboard"),
        new("calculator", "Calculator", "Sum"), new("monitor", "System monitor", "TaskManager"), new("files", "File Explorer", "Folder"), new("desktop", "Show desktop", "Display"), new("lock", "Lock", "Lock")
    };
    public static readonly string[] First = { "wifi", "bluetooth", "sound", "mic", "night", "dark" };
    private const string App = "app:", Little = "|small";

    /// <summary>The kind behind an entry in the settings; a program has its own.</summary>
    public static TileKind? Of(string entry)
    {
        var id = Plain(entry); if (!id.StartsWith(App)) return All.FirstOrDefault(k => k.Id == id);
        var target = id[App.Length..]; return target.Length == 0 ? null : new TileKind(id, AppList.NameOf(target), "Open");
    }
    public string? Target => Id.StartsWith(App) ? Id[App.Length..] : null;
    public static string Plain(string entry) => IsSmall(entry) ? entry[..^Little.Length] : entry;
    public static bool IsSmall(string entry) => entry.EndsWith(Little);
    public static string Entry(string id, bool small) => small ? id + Little : id;

    /// <summary>Those that were chosen, without what no longer exists.</summary>
    public static List<string> Chosen => (Theme.Now.Tiles ?? First.ToList()).Where(t => t != null && Of(t) != null).DistinctBy(Plain).ToList();
    public static bool HasApp(string target) => Chosen.Any(t => Plain(t).Equals(App + target, StringComparison.OrdinalIgnoreCase));
    public static void SwitchApp(string target) { var all = Chosen; if (all.RemoveAll(t => Plain(t).Equals(App + target, StringComparison.OrdinalIgnoreCase)) == 0) all.Add(App + target); Theme.Set(p => p.Tiles = all); }
}

/// <summary>One tile. While the panel is being arranged it can be dragged, taken away and made small or wide.</summary>
internal sealed class QuickTile : Grid
{
    public const double Wide = 177, Narrow = 88.5;
    public TileKind Kind { get; }
    public bool Small { get; }
    public string Entry => TileKind.Entry(Kind.Id, Small);
    private readonly Toggle _body; private readonly Toggle? _switch; private readonly TextBlock _state = new() { FontSize = 12, TextTrimming = TextTrimming.CharacterEllipsis };

    private static Style Of(string key) => (Style)Application.Current.FindResource(key);

    public QuickTile(TileKind kind, bool small, Action main, Action? list)
    {
        (Kind, Small) = (kind, small); Width = small ? Narrow : Wide; RenderTransform = new TranslateTransform();
        _state.SetResourceReference(TextBlock.ForegroundProperty, "Quiet"); _state.SetResourceReference(TextBlock.FontFamilyProperty, "Small"); _state.Visibility = Visibility.Collapsed;
        var picture = kind.Target is { } t ? Icons.Get(t) : null;
        _body = new Toggle { Flips = false, Margin = new Thickness(5), Style = Of(small ? "TileSmall" : "TileButton"), Tag = picture == null ? Glyphs.Get(kind.Glyph) : Geometry.Empty };
        AutomationProperties.SetName(_body, kind.Name); Children.Add(_body);
        if (small) { _body.ToolTip = kind.Name; _body.Click += (_, _) => main(); }
        else { var name = new TextBlock { Text = kind.Name, FontWeight = FontWeights.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis }; _body.Content = new StackPanel { Children = { name, _state } }; _body.Click += (_, _) => (list ?? main)(); }
        if (list != null) _body.MouseRightButtonUp += (_, e) => { e.Handled = true; list(); };
        if (picture != null) Children.Add(new Image { Source = picture, Width = 24, Height = 24, IsHitTestVisible = false, VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = small ? HorizontalAlignment.Center : HorizontalAlignment.Left, Margin = new Thickness(small ? 0 : 25, 0, 0, 0) });
        if (list == null || small) return;
        Children.Add(new Viewbox { Width = 7, HorizontalAlignment = HorizontalAlignment.Right, Margin = new Thickness(0, 0, 17, 0), IsHitTestVisible = false, Opacity = 0.6, Child = new System.Windows.Shapes.Path { Data = Glyphs.Get("Right"), Style = Of("Line") } });
        _switch = new Toggle { Flips = false, Margin = new Thickness(5, 0, 0, 0), Style = Of("TileSwitch") }; AutomationProperties.SetName(_switch, kind.Name + " on or off"); _switch.Click += (_, _) => main(); Children.Add(_switch);
    }

    /// <summary>How things are. No text for one that only does something.</summary>
    public void Show(bool on, string text, bool there = true, Geometry? icon = null)
    {
        _body.IsChecked = on; if (icon != null) _body.Tag = icon; Say(text);
        if (_switch != null) { _switch.IsChecked = on; _switch.IsEnabled = there; } else _body.IsEnabled = there;
    }
    public void Say(string text) { _state.Text = text; _state.Visibility = text.Length > 0 ? Visibility.Visible : Visibility.Collapsed; if (Small) _body.ToolTip = text.Length > 0 ? $"{Kind.Name}: {text}" : Kind.Name; }

    /// <summary>Puts the handles on it.</summary>
    public void Arrange(Action remove, Action size, MouseButtonEventHandler grab, MouseEventHandler drag, MouseButtonEventHandler drop)
    {
        var cover = new Border { Margin = new Thickness(5), CornerRadius = new CornerRadius(18), Background = Brushes.Transparent, BorderThickness = new Thickness(1), Opacity = 0.45, Cursor = Cursors.SizeAll }; cover.SetResourceReference(Border.BorderBrushProperty, "Quiet");
        cover.MouseLeftButtonDown += grab; cover.MouseMove += drag; cover.MouseLeftButtonUp += drop; Children.Add(cover);
        Button Handle(string glyph, string name, Action act, HorizontalAlignment x, VerticalAlignment y)
        {
            var disc = new Border { Width = 22, Height = 22, CornerRadius = new CornerRadius(11), Child = new Viewbox { Width = 10, Child = new System.Windows.Shapes.Path { Data = Glyphs.Get(glyph), Fill = (Brush)Application.Current.FindResource("OnAccent") } } }; disc.SetResourceReference(Border.BackgroundProperty, "Accent");
            var b = new Button { Style = Of("Press"), Width = 26, Height = 26, HorizontalAlignment = x, VerticalAlignment = y, Content = disc, ToolTip = name }; AutomationProperties.SetName(b, $"{name} {Kind.Name}"); b.Click += (_, _) => act(); return b;
        }
        Children.Add(Handle("Less", "Remove", remove, HorizontalAlignment.Left, VerticalAlignment.Top)); Children.Add(Handle("Size", Small ? "Make wider" : "Make smaller", size, HorizontalAlignment.Right, VerticalAlignment.Bottom));
    }

    /// <summary>Glides from where it was to where it is.</summary>
    public void From(double dx, double dy)
    {
        if (!Motion.On || Math.Abs(dx) + Math.Abs(dy) < 1) return;
        var m = (TranslateTransform)RenderTransform; var time = TimeSpan.FromMilliseconds(220 * Theme.Time); var ease = new CubicEase { EasingMode = EasingMode.EaseOut };
        m.BeginAnimation(TranslateTransform.XProperty, new DoubleAnimation(dx, 0, time) { EasingFunction = ease }); m.BeginAnimation(TranslateTransform.YProperty, new DoubleAnimation(dy, 0, time) { EasingFunction = ease });
    }
}

/// <summary>Switches of Windows that are as simple as a single value.</summary>
internal static class Switches
{
    [DllImport("kernel32")] private static extern uint SetThreadExecutionState(uint what);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern IntPtr SendMessageTimeoutW(IntPtr h, uint msg, IntPtr w, string l, uint flags, uint ms, out IntPtr result);
    private const string Themes = @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

    /// <summary>Neither the screen nor the computer goes to sleep by itself while this is on. It ends with clearbar.</summary>
    public static bool Awake { get => _awake; set { _awake = value; SetThreadExecutionState(value ? 0x80000003 : 0x80000000); } }
    private static bool _awake;

    public static bool Dark
    {
        get => Microsoft.Win32.Registry.GetValue(Themes, "AppsUseLightTheme", 1) is 0;
        set
        {
            foreach (var name in new[] { "AppsUseLightTheme", "SystemUsesLightTheme" }) Microsoft.Win32.Registry.SetValue(Themes, name, value ? 0 : 1, Microsoft.Win32.RegistryValueKind.DWord);
            Task.Run(() => SendMessageTimeoutW(new IntPtr(0xFFFF), 0x1A, IntPtr.Zero, "ImmersiveColorSet", 2, 1000, out _)); // tells all programs
        }
    }
}
