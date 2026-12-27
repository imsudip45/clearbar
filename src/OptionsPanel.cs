using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;

namespace Clearbar;

/// <summary>The settings of clearbar: everything that can be chosen, in one place.</summary>
public sealed class OptionsPanel : PanelWindow
{
    public const int LookTab = 0, BarTab = 1, ClockTab = 2, PacksTab = 3, PartsTab = 4, KeysTab = 5, TrayTab = 6, AboutTab = 7;
    private static readonly (string Name, string Icon)[] Pages = { ("Appearance", "Glass"), ("Dock", "Taskbar"), ("Clock", "Clock"), ("Themes", "Packs"), ("Components", "New"), ("Window buttons", "Window"), ("System tray", "Up"), ("About", "Info") };
    private readonly StackPanel _body = new();
    private readonly List<Button> _tabs = new();
    private readonly TextBlock _title = new() { FontSize = 21, FontWeight = FontWeights.SemiBold, Margin = new Thickness(6, 6, 0, 14) };
    private readonly ScrollViewer _scroll;
    private int _tab;

    public OptionsPanel()
    {
        Title = "clearbar settings"; Width = 846; Height = 648;
        var side = new StackPanel { Width = 176, Margin = new Thickness(0, 0, 18, 0) };
        side.Children.Add(new TextBlock { Text = "Settings", Style = Of("Heading"), Margin = new Thickness(14, 10, 0, 12) });
        foreach (var (name, icon) in Pages)
        {
            int n = _tabs.Count;
            var b = new Button { Style = Of("Press"), Height = 44, Margin = new Thickness(0, 0, 0, 3), Padding = new Thickness(14, 0, 14, 0), HorizontalContentAlignment = HorizontalAlignment.Left, Content = new StackPanel { Orientation = Orientation.Horizontal, Children = { Picture(icon), new TextBlock { Text = name, VerticalAlignment = VerticalAlignment.Center } } } };
            AutomationProperties.SetName(b, name); b.Click += (_, _) => Go(n); side.Children.Add(b); _tabs.Add(b);
        }
        _title.SetResourceReference(TextBlock.FontFamilyProperty, "Big"); DockPanel.SetDock(side, Dock.Left); DockPanel.SetDock(_title, Dock.Top);
        _scroll = new ScrollViewer { Content = _body, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Focusable = false, Margin = new Thickness(0, 0, -10, 0) };
        Content = new GlassPanel { Radius = new CornerRadius(26), Margin = new Thickness(Air), Padding = new Thickness(16), Content = new DockPanel { Children = { side, _title, _scroll } } };
        Updates.Changed += () => Dispatcher.BeginInvoke(() => { if (IsUp && _tab == AboutTab) Fill(); });
        Taskbar.Changed += () => { if (IsUp && _tab == BarTab) Fill(); };
    }

    private static Style Of(string key) => (Style)Application.Current.FindResource(key);
    private static Brush Paint(string key) => (Brush)Application.Current.FindResource(key);

    public void Open(int tab, Spot spot) { if (IsUp) { Go(tab); return; } _tab = tab; Toggle(spot); }
    protected override void Opening() { _scroll.ScrollToTop(); Fill(); if (_tab == PacksTab) Updates.LookForPacks(); }
    /// <summary>Made ready at the start, without asking for new packs: that waits until somebody opens the page.</summary>
    protected override void Warm() => Fill();
    private void Go(int tab) { bool down = tab > _tab, same = tab == _tab; _tab = tab; _scroll.ScrollToTop(); Fill(); if (tab == PacksTab) Updates.LookForPacks(); if (!same) Motion.In(_body, 0, down ? 18 : -18, 220); }

    internal void Fill()
    {
        for (int i = 0; i < _tabs.Count; i++) _tabs[i].Background = i == _tab ? Paint("Hover") : Brushes.Transparent;
        _title.Text = Pages[_tab].Name; _body.Children.Clear();
        switch (_tab) { case LookTab: FillLook(); break; case BarTab: FillBar(); break; case ClockTab: FillClock(); break; case PacksTab: FillPacks(); break; case PartsTab: FillParts(); break; case KeysTab: FillKeys(); break; case TrayTab: FillTray(); break; default: FillAbout(); break; }
    }

    internal void Show_(int tab) { _tab = tab; Fill(); }

    // ---- look ----

    private void FillLook()
    {
        Pick("Transparency", "How much of the background shows through", Theme.Glasses.Select(g => g.Name), new[] { "High", "Medium", "Low" }, Theme.Now.Glass, n => Theme.Set(p => p.Glass = n));
        var pack = Packs.Now; var colours = new UniformGrid { Rows = 1, HorizontalAlignment = HorizontalAlignment.Right };
        foreach (var h in Theme.Highlights)
        {
            var dot = new System.Windows.Shapes.Ellipse { Width = 20, Height = 20, Fill = Theme.Metal(h.Light, h.Colour) };
            var b = new Button { Style = Of("Press"), Width = 38, Height = 38, Margin = new Thickness(3, 0, 0, 0), Content = dot, ToolTip = h.Name, IsEnabled = pack == null, Opacity = pack == null ? 1 : 0.4, Background = Theme.Now.Highlight == h.Name && pack == null ? Paint("Hover") : Brushes.Transparent };
            AutomationProperties.SetName(b, h.Name); b.Click += (_, _) => { Theme.Set(p => p.Highlight = h.Name); Fill(); }; colours.Children.Add(b);
        }
        _body.Children.Add(Side("Accent colour", pack == null ? "Used for active items and switches" : $"Set by the {pack.Name} theme", colours));
        Choose("Size", "Size of the menu bar, dock and panels", Theme.Sizes.Select(s => s.Name), Theme.Now.Size, n => Theme.Set(p => p.Size = n));
        Pick("Animation speed", SystemParameters.ClientAreaAnimation ? "How fast panels open and close" : "Animations are turned off in Windows settings", Theme.Motions.Select(m => m.Name), new[] { "Fast", "Normal", "Slow" }, Theme.Now.Motion, n => Theme.Set(p => p.Motion = n));
    }

    /// <summary>One of a few, side by side.</summary>
    private void Choose(string name, string? about, IEnumerable<string> all, string now, Action<string> act)
    {
        var line = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (var one in all)
        {
            var b = new Button { Style = Of("Press"), Height = 34, MinWidth = 74, Padding = new Thickness(12, 0, 12, 0), Margin = new Thickness(3, 0, 0, 0), Background = one == now ? Paint("Hover") : Brushes.Transparent, Content = new TextBlock { Text = one, FontSize = 13 } };
            AutomationProperties.SetName(b, one); AutomationProperties.SetItemStatus(b, one == now ? "on" : ""); b.Click += (_, _) => { act(one); Fill(); }; line.Children.Add(b);
        }
        _body.Children.Add(Side(name, about, line));
    }
    /// <summary>The same, where the names shown are others than those kept.</summary>
    private void Pick(string name, string? about, IEnumerable<string> values, IEnumerable<string> shown, string now, Action<string> act) { var v = values.ToList(); var s = shown.ToList(); Choose(name, about, s, v.IndexOf(now) is >= 0 and var i ? s[i] : s[0], n => act(v[s.IndexOf(n)])); }
    private static Border Side(string name, string? about, FrameworkElement right)
    {
        right.VerticalAlignment = VerticalAlignment.Center; DockPanel.SetDock(right, Dock.Right);
        return Row(new DockPanel { Margin = new Thickness(16, 0, 9, 0), Children = { right, Words(name, about) } });
    }

    // ---- bar ----

    private void FillBar()
    {
        _body.Children.Add(Switch("Taskbar", "Replace the Windows taskbar", "Hides the Windows taskbar while clearbar is running", Taskbar.Wanted, Taskbar.Switch));
        _body.Children.Add(Switch("Down", "Automatically hide the dock", "Move the pointer to the bottom edge to show it", Theme.Now.AutoHide, BarWindow.AutoHide));
        _body.Children.Add(Switch("Window", "Show over maximised windows", "When off, maximised windows end above the dock", Theme.Now.Floats, BarWindow.Float));
        if (Screens.All().Count > 1) _body.Children.Add(Switch("Display", "Show on all displays", "When off, the menu bar and dock are on the main display only", Theme.Now.EveryScreen, BarWindow.Everywhere));
        _body.Children.Add(Switch("Size", "Magnification", "Icons grow under the pointer", Theme.Now.Magnify, on => Theme.Set(p => p.Magnify = on)));
        _body.Children.Add(Switch("Start", "Start with Windows", "Opens clearbar when you sign in", Startup.On, Startup.Switch));
        _body.Children.Add(new TextBlock { Text = "When replacing the Windows taskbar", Style = Of("Heading"), Margin = new Thickness(6, 12, 0, 8) });
        _body.Children.Add(Switch("Keyboard", "Open Start with the Windows key", "Uses the clearbar Start menu", Theme.Now.StartKey, BarWindow.StartKey));
        _body.Children.Add(Switch("Bell", "Use clearbar notifications", "Includes the volume and brightness indicators", Theme.Now.Popups, BarWindow.Popups));
    }

    // ---- packs ----

    private void FillPacks()
    {
        var grid = new UniformGrid { Columns = 2, Margin = new Thickness(-5, -5, 5, 0) };
        grid.Children.Add(Card("", "Default", "No theme", new Pack { Light = "#FFFFFF", Deep = "#C3CCDA", Ink = "#0C121E" }));
        var season = Packs.All.FirstOrDefault(p => p.InSeason);
        grid.Children.Add(Card(Packs.Season, "Seasonal", season == null ? "Changes with the season" : $"Current theme: {season.Name}", season ?? new Pack()));
        foreach (var p in Packs.All.OrderByDescending(p => p.InSeason)) grid.Children.Add(Card(p.Id, p.Name, p.About, p));
        _body.Children.Add(grid);
    }

    private Button Card(string id, string name, string about, Pack pack)
    {
        bool used = Theme.Now.Pack == id;
        var ink = (Color)ColorConverter.ConvertFromString(pack.Ink); var deep = (Color)ColorConverter.ConvertFromString(pack.Deep);
        var sky = new LinearGradientBrush(Color.FromRgb((byte)((ink.R * 3 + deep.R) / 4), (byte)((ink.G * 3 + deep.G) / 4), (byte)((ink.B * 3 + deep.B) / 4)), ink, 60);
        var decoration = new Ornament { Pack = pack, Moves = used, Radius = 14 };
        var start = new Viewbox { Width = 24, Child = new System.Windows.Shapes.Path { Width = 24, Height = 24, Stretch = Stretch.Uniform, Data = pack.Start == null ? (Geometry)Application.Current.FindResource("StartShapePlain") : Shapes.Get(pack.Start), Fill = Theme.Metal(pack.Light, pack.Deep) } };
        var picture = new Border { Height = 74, CornerRadius = new CornerRadius(14), Background = sky, BorderBrush = Paint("LitEdge"), BorderThickness = new Thickness(1), Child = new Grid { Children = { decoration, start } } };
        var words = new StackPanel { Margin = new Thickness(4, 8, 4, 0) };
        words.Children.Add(new TextBlock { Text = name, FontWeight = FontWeights.SemiBold });
        words.Children.Add(new TextBlock { Text = about, FontSize = 12, Foreground = Paint("Quiet"), TextTrimming = TextTrimming.CharacterEllipsis });
        var whole = new StackPanel { Children = { picture, words } };
        var card = new Button { Style = Of("Press"), Margin = new Thickness(5), Padding = new Thickness(9, 9, 9, 10), HorizontalContentAlignment = HorizontalAlignment.Stretch, Content = whole, Background = used ? Paint("AccentSoft") : Brushes.Transparent };
        AutomationProperties.SetName(card, used ? $"{name}, in use" : name);
        card.MouseEnter += (_, _) => decoration.Moves = true; card.MouseLeave += (_, _) => decoration.Moves = Theme.Now.Pack == id;
        card.Click += (_, _) => { Packs.Use(id); Fill(); };
        return card;
    }

    // ---- clock ----

    private void FillClock()
    {
        var c = Theme.Now.Clock; var face = new ClockFace { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center }; face.SetResourceReference(ForegroundProperty, "Ink");
        _body.Children.Add(new Border { Height = 56, CornerRadius = new CornerRadius(20), Margin = new Thickness(0, 0, 10, 12), Background = Paint("BarTint"), Child = face });
        void One(string name, string? about, string[] values, string[]? shown, string now, Action<ClockStyle, string> act) => Pick(name, about, values, shown ?? values, now, v => ClockFace.Set(s => act(s, v)));
        void Yes(string icon, string name, bool now, Action<ClockStyle, bool> act) => _body.Children.Add(Switch(icon, name, null, now, on => ClockFace.Set(s => act(s, on))));
        var t = new DateTime(DateTime.Now.Year, 12, 27);
        One("Time format", null, ClockFace.Hourss, new[] { "Windows default", "12-hour", "24-hour" }, c.Hours, (s, v) => s.Hours = v);
        Yes("Clock", "Show AM and PM", c.Half, (s, on) => s.Half = on); Yes("Clock", "Show seconds", c.Seconds, (s, on) => s.Seconds = on);
        One("Day of the week", null, ClockFace.Days, new[] { "Off", t.ToString("ddd"), t.ToString("dddd") }, c.Day, (s, v) => s.Day = v);
        One("Date format", null, ClockFace.Dates, ClockFace.Dates.Select(d => d == "Off" ? d : ClockFace.DateText(t, d, c.MonthFirst)).ToArray(), c.Date, (s, v) => s.Date = v);
        _body.Children.Add(Switch("Calendar", "Show the month before the day", null, c.MonthFirst, on => { ClockFace.Set(s => s.MonthFirst = on); Dispatcher.BeginInvoke(Fill); }));
        One("Order", null, new[] { "date", "time" }, new[] { "Date first", "Time first" }, c.TimeFirst ? "time" : "date", (s, v) => s.TimeFirst = v == "time");
        One("Font", null, ClockFace.Fonts.Select(x => x.Name).ToArray(), null, c.Font, (s, v) => s.Font = v);
        One("Font weight", null, ClockFace.Weights, null, c.Weight, (s, v) => s.Weight = v);
        One("Text size", null, ClockFace.Sizes, null, c.Size, (s, v) => s.Size = v);
        One("Text colour", null, ClockFace.Colours, new[] { "White", "Accent" }, c.Colour, (s, v) => s.Colour = v);
    }

    // ---- components, tray, about ----

    /// <summary>Opens quick settings, ready to be arranged.</summary>
    internal static Action ArrangeTiles { get; set; } = () => { };
    private void FillParts()
    {
        var arrange = new Button { Style = Of("Press"), Height = 34, MinWidth = 74, Padding = new Thickness(14, 0, 14, 0), Background = Paint("Hover"), Content = new TextBlock { Text = "Customise" } }; AutomationProperties.SetName(arrange, "Customise quick settings");
        arrange.Click += (_, _) => ArrangeTiles(); _body.Children.Add(Side("Quick settings", "Add, remove, resize or reorder tiles", arrange));
        foreach (var p in Parts.All) _body.Children.Add(Switch(p.Icon, p.Name, p.About, Parts.Has(p.Id), on => Parts.Switch(p.Id, on)));
    }

    /// <summary>The programs that are open.</summary>
    internal static Func<IEnumerable<AppItem>> OpenApps { get; set; } = () => Array.Empty<AppItem>();
    private void FillKeys()
    {
        _body.Children.Add(Switch("Window", "Use clearbar window buttons", "Replaces minimise, maximise and close in supported apps", Theme.Now.WindowKeys, async on => { WindowKeys.Switch(on); Fill(); if (!on) return; await Task.Delay(700); if (IsUp && _tab == KeysTab) Fill(); }));
        if (!Theme.Now.WindowKeys) return;
        _body.Children.Add(new TextBlock { Text = "Open apps", Style = Of("Heading"), Margin = new Thickness(6, 12, 0, 8) });
        foreach (var app in OpenApps().OrderBy(a => a.Name, StringComparer.CurrentCultureIgnoreCase).ToList())
        {
            bool allowed = !Theme.Now.KeysNot.Contains(app.Target, StringComparer.OrdinalIgnoreCase), can = !allowed || WindowKeys.Knows(app) != false;
            _body.Children.Add(Switch(app.Icon, app.Name, can ? null : "Not supported by this app", allowed && can, on => WindowKeys.Allow(app.Target, on), can));
        }
    }

    private void FillTray()
    {
        _body.Children.Add(Switch("Up", "Show tray icons", "Icons of apps running in the background", Tray.On, on => { Tray.Switch(on); Dispatcher.BeginInvoke(Fill, System.Windows.Threading.DispatcherPriority.Background); }));
        if (!Tray.On) return;
        _body.Children.Add(new TextBlock { Text = "Always show these icons", Style = Of("Heading"), Margin = new Thickness(6, 12, 0, 8) });
        foreach (var icon in Tray.OnBar.Concat(Tray.InPanel).OrderBy(i => i.Label, StringComparer.CurrentCultureIgnoreCase).ToList())
            _body.Children.Add(Switch(icon.Image, icon.Label.Split('\n')[0], null, icon.Promoted, on => Tray.Promote(icon, on)));
    }

    private void FillAbout()
    {
        _body.Children.Add(Update());
        if (!Packaged.Is) _body.Children.Add(Switch("Update", "Automatic updates", Packaged.Installed ? "Installed when you are not using the computer" : "Available in the installed version only", Theme.Now.AutoUpdate && Packaged.Installed, on => { Theme.Set(p => p.AutoUpdate = on); if (on) Updates.Look(false); }, Packaged.Installed));
        void Link(string name, string about, string act, string target)
        {
            var b = new Button { Style = Of("Press"), Height = 34, MinWidth = 74, Padding = new Thickness(14, 0, 14, 0), Background = Paint("Hover"), Content = new TextBlock { Text = act } }; AutomationProperties.SetName(b, name);
            b.Click += (_, _) => { Dismiss(false); Shell.Open(target); }; _body.Children.Add(Side(name, about, b));
        }
        Link("Windows settings", "Open the Windows Settings app", "Open", "ms-settings:");
        Link("Source code", "Open source under the MIT licence", "View", "https://github.com/imsudip45/clearbar");
        Link("Privacy policy", "clearbar does not collect personal data", "View", "https://github.com/imsudip45/clearbar/blob/main/PRIVACY.md");
        Link("Report a problem", "Create an issue on GitHub", "Report", "https://github.com/imsudip45/clearbar/issues");
    }

    private FrameworkElement Update()
    {
        var (text, act, run) = Updates.Say();
        var words = Words($"Version {Updates.Mine}", text); var line = new DockPanel { Margin = new Thickness(12, 0, 12, 0) };
        var button = new Button { Style = Of("Press"), Height = 34, Padding = new Thickness(14, 0, 14, 0), Background = Paint("Hover"), Content = new TextBlock { Text = act }, IsEnabled = run != null, Opacity = run == null ? 0.5 : 1 };
        button.Click += (_, _) => run?.Invoke(); DockPanel.SetDock(button, Dock.Right); line.Children.Add(button);
        var icon = Picture("Info"); DockPanel.SetDock(icon, Dock.Left); line.Children.Add(icon); line.Children.Add(words);
        return Row(line);
    }

    private static StackPanel Words(string name, string? about)
    {
        var s = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        s.Children.Add(new TextBlock { Text = name, TextTrimming = TextTrimming.CharacterEllipsis });
        if (!string.IsNullOrEmpty(about)) s.Children.Add(new TextBlock { Text = about, FontSize = 12, Foreground = Paint("Quiet"), TextTrimming = TextTrimming.CharacterEllipsis });
        return s;
    }
    private static Viewbox Picture(string icon) => new() { Width = 19, Margin = new Thickness(0, 0, 14, 0), Child = new System.Windows.Shapes.Path { Data = Glyphs.Get(icon), Style = Of("Line") } };
    private static Border Row(UIElement inside) => new() { MinHeight = 56, CornerRadius = new CornerRadius(16), Background = Paint("Tile"), Margin = new Thickness(0, 0, 10, 6), Child = inside };

    private static Border Switch(object? icon, string name, string? about, bool on, Action<bool> act, bool enabled = true)
    {
        var line = new DockPanel { Margin = new Thickness(12, 0, 12, 0) };
        var toggle = new Toggle { Style = Of("Switch"), IsChecked = on, IsEnabled = enabled }; AutomationProperties.SetName(toggle, name);
        toggle.Click += (_, _) => act(toggle.IsChecked == true); DockPanel.SetDock(toggle, Dock.Right); line.Children.Add(toggle);
        FrameworkElement picture = icon is ImageSource s ? new Image { Source = s, Width = 18, Height = 18, Margin = new Thickness(0, 0, 14, 0) } : Picture(icon as string ?? "Info");
        DockPanel.SetDock(picture, Dock.Left); line.Children.Add(picture); line.Children.Add(Words(name, about));
        return Row(line);
    }
}

/// <summary>What people see once, right after clearbar has taken the taskbar's place.</summary>
public sealed class WelcomePanel : PanelWindow
{
    public WelcomePanel(Action packs)
    {
        Title = "clearbar welcome"; Width = 476; Height = 380;
        var quiet = (Brush)Application.Current.FindResource("Quiet");
        var lines = new StackPanel();
        lines.Children.Add(new TextBlock { Text = "Welcome to clearbar", FontSize = 24, FontWeight = FontWeights.SemiBold, FontFamily = (FontFamily)Application.Current.FindResource("Big"), Margin = new Thickness(0, 0, 0, 8) });
        lines.Children.Add(new TextBlock { Text = "clearbar now replaces the Windows taskbar and opens when you sign in. You can restore the Windows taskbar at any time.", TextWrapping = TextWrapping.Wrap, Foreground = quiet, LineHeight = 21 });
        foreach (var (key, what) in new[] { ("Alt+Space", "Search"), ("Windows key", "Start menu"), ("Right-click", "Menu and settings") })
            lines.Children.Add(new DockPanel { Margin = new Thickness(0, 10, 0, 0), Children = { new Border { Width = 96, Padding = new Thickness(0, 4, 0, 5), CornerRadius = new CornerRadius(9), Background = (Brush)Application.Current.FindResource("Hover"), Margin = new Thickness(0, 0, 14, 0), Child = new TextBlock { Text = key, FontSize = 12.5, HorizontalAlignment = HorizontalAlignment.Center } }, new TextBlock { Text = what, VerticalAlignment = VerticalAlignment.Center } } });
        var buttons = new UniformGrid { Rows = 1, Margin = new Thickness(-4, 20, -4, -2) };
        void Add(string text, Action act, string back) { var b = new Button { Style = (Style)Application.Current.FindResource("Press"), Height = 42, Margin = new Thickness(4, 0, 4, 0), Background = (Brush)Application.Current.FindResource(back), Content = new TextBlock { Text = text, FontWeight = FontWeights.SemiBold } }; AutomationProperties.SetName(b, text); b.Click += (_, _) => { Dismiss(true); act(); }; buttons.Children.Add(b); }
        Add("Restore", () => Taskbar.Switch(false), "Tile"); Add("Choose a theme", packs, "Hover"); Add("Continue", () => { }, "AccentSoft");
        lines.Children.Add(buttons);
        Content = new GlassPanel { Radius = new CornerRadius(26), Margin = new Thickness(Air), Padding = new Thickness(24, 20, 24, 20), VerticalAlignment = VerticalAlignment.Bottom, Content = lines };
    }
}
