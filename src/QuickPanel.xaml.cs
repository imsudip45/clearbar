using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;

namespace Clearbar;

public sealed class ProgramVolume(string name, ImageSource? icon, int percent, Action<int> set)
{
    private double _percent = percent;
    public string Name => name;
    public ImageSource? Icon => icon;
    public double Percent { get => _percent; set { _percent = value; set((int)value); } }
}

public partial class QuickPanel : PanelWindow
{
    private bool _filling;
    public event Action? Changed;
    public QuickPanel() { InitializeComponent(); Build(); Refresh(); _look.Tick += (_, _) => { if (!IsUp) _look.Stop(); else if (_working == null && !Menus.IsOpen) ShowDevices(); }; }

    protected override Point Place(Rect island) => new(island.Right - Width + Air, island.Top - 12 + Air - Height);
    protected override async void Opening()
    {
        _editing = _wantsEdit; _wantsEdit = false; Build(); Page(Main); Refresh();
        var b = await Brightness.Read(); _dims = b != null; ShowSections();
        if (b is { } v) { _filling = true; Bright.Value = v; BrightText.Text = v + "%"; _filling = false; }
    }
    protected override void Opened() => Volume.Focus();
    protected override bool Back() { if (Main.IsVisible) { if (!_editing) return false; Edit(false); return true; } Page(Main); return true; }

    private sealed record State(bool Wifi, bool Cable, bool? WifiOn, bool? BlueOn, (int Percent, bool Muted)? Sound, (int Percent, bool Charging)? Battery, bool? Mic = null);
    /// <summary>Made-up contents, for pictures.</summary>
    internal void Sample(string page)
    {
        _sample = true;
        Fill(new State(true, false, true, true, (64, false), (80, false), false)); _dims = true; if (page == "edit") Edit(true); ShowSections(); Bright.Value = 70; BrightText.Text = "70%";
        var home = new Network("Home", "Home", 90, 9, true); var cafe = new Network("Corner Café", "", 60, 7, true);
        if (page is "wifi" or "password") { _kind = Radios.Wifi; DevicesTitle.Text = "Wi-Fi"; Page(Devices); FillWifi(true, new Wireless.State(true, false, "Home", new() { home, cafe, new("Library", "", 45, 1, true), new("Office", "Office", 20, 7, true) })); if (page == "password") AskPassword(cafe); }
        if (page == "bluetooth") { _kind = Radios.Bluetooth; DevicesTitle.Text = "Bluetooth"; Page(Devices); FillBlue(true, new() { new("Headphones", 1, 0x240404, true, true), new("Mouse", 2, 0x2580, false, true) }, false); }
        if (page == "sound") Page(Mixer);
        _look.Stop();
    }
    private bool _sample;

    private static async Task<State> Ask() { var (wifi, cable) = Machine.Network(); return new(wifi, cable, await Radios.Read(Radios.Wifi) ?? (wifi ? true : null), await Radios.Read(Radios.Bluetooth) ?? (Machine.Bluetooth() ? true : null), Audio.Read(), Machine.Battery(), Audio.MicMuted()); }

    /// <summary>Asking Windows takes a moment, so the panel opens with what it knew and is set right as soon as the answers are in.</summary>
    private async void Refresh() { var s = await Task.Run(Ask); if (!_sample) Fill(s); }

    private void Fill(State s)
    {
        _filling = true;
        _knows = s;
        if (Tile("wifi") is { } w) { w.Show(s.WifiOn == true, _busy.Contains(Radios.Wifi) ? _says : s.Wifi ? "Connected" : s.Cable ? "Ethernet" : s.WifiOn switch { true => "Not connected", false => "Off", _ => "Not available" }, s.WifiOn != null); }
        if (Tile("bluetooth") is { } b) b.Show(s.BlueOn == true, _busy.Contains(Radios.Bluetooth) ? _says : s.BlueOn switch { true => "On", false => "Off", _ => "Not available" }, s.BlueOn != null);
        Tile("night")?.Show(Theme.Now.Night, Theme.Now.Night ? "On" : "Off"); Tile("mic")?.Show(s.Mic == false, s.Mic switch { true => "Muted", false => "On", _ => "Not found" }, s.Mic != null, Glyphs.Get(s.Mic == true ? "MicOff" : "Mic"));
        Tile("dark")?.Show(Switches.Dark, Switches.Dark ? "On" : "Off"); Tile("awake")?.Show(Switches.Awake, Switches.Awake ? "On" : "Off"); Tile("hide")?.Show(Theme.Now.AutoHide, Theme.Now.AutoHide ? "On" : "Off");
        bool flies = s.WifiOn != true && s.BlueOn != true; Tile("flight")?.Show(flies, flies ? "On" : "Off", s.WifiOn != null || s.BlueOn != null);
        ShowSections(); WarmSlider.Value = Theme.Now.Warmth; WarmText.Text = Theme.Now.Warmth + "%";
        var a = s.Sound;
        Volume.IsEnabled = a != null;
        Tile("sound")?.Show(a is { Muted: false }, a == null ? "No device" : a.Value.Muted ? "Muted" : "On", a != null, a is var (level, muted) ? Glyphs.Volume(level, muted) : Glyphs.Get("Mute"));
        if (!Volume.IsMouseCaptureWithin) { Volume.Value = a?.Percent ?? 0; VolumeText.Text = (a?.Percent ?? 0) + "%"; }
        if (s.Battery is var (p, charging)) { BatteryText.Text = p + "%"; BatteryIcon.Data = Glyphs.Battery(p, charging); }
        _filling = false;
    }

    // ---- the tiles ----

    private State? _knows; private bool _editing, _wantsEdit, _dims; private string _says = "";
    private QuickTile? Tile(string id) => Tiles.Children.OfType<QuickTile>().FirstOrDefault(t => t.Kind.Id == id);
    /// <summary>The programs on the bar, to choose tiles from.</summary>
    internal Func<IEnumerable<AppItem>> Bar { get; set; } = () => Array.Empty<AppItem>();
    internal Action OpenMonitor { get; set; } = () => { };
    internal Action ShowDesktop { get; set; } = () => { };

    private void Build()
    {
        Tiles.Children.Clear();
        foreach (var entry in TileKind.Chosen)
        {
            var kind = TileKind.Of(entry)!; Action? list = kind.Id switch { "wifi" => () => { Refresh(); OpenDevices(Radios.Wifi); }, "bluetooth" => () => { Refresh(); OpenDevices(Radios.Bluetooth); }, "sound" => () => Page(Mixer), _ => null };
            var tile = new QuickTile(kind, TileKind.IsSmall(entry), () => Do(kind), list); Tiles.Children.Add(tile);
            if (_editing) tile.Arrange(() => Flow(() => Tiles.Children.Remove(tile)), () => Resize(tile), Grab, Drag, LetGo);
        }
        TileScroll.MaxHeight = Math.Clamp((Screen.Height > 0 ? Screen.Height : 1080) - 470, 160, 4 * 78 + 2); if (_knows != null) Fill(_knows);
        EditBox.Visibility = DoneButton.Visibility = ResetButton.Visibility = _editing ? Visibility.Visible : Visibility.Collapsed; PowerButton.Visibility = GearButton.Visibility = EditButton.Visibility = _editing ? Visibility.Collapsed : Visibility.Visible;
        ShowSections(); if (_editing) FillChips();
    }

    private void ShowSections()
    {
        bool Has(string what) => !Theme.Now.QuickHides.Contains(what); Visibility If(bool on) => on ? Visibility.Visible : Visibility.Collapsed;
        VolumeBox.Visibility = If(Has("volume")); BrightBox.Visibility = If(_dims && Has("brightness")); WarmBox.Visibility = If(Theme.Now.Night);
        SliderBox.Visibility = If(!_editing && (Has("volume") || _dims && Has("brightness") || Theme.Now.Night)); BatteryBox.Visibility = If(!_editing && _knows?.Battery != null && Has("battery"));
    }

    private async void Do(TileKind kind)
    {
        void Leave(Action act) { Dismiss(true); Dispatcher.BeginInvoke(act, System.Windows.Threading.DispatcherPriority.Background); }
        if (kind.Target is { } target) { Leave(() => Shell.Open(target)); return; }
        switch (kind.Id)
        {
            case "wifi": Flip(Radios.Wifi, _knows?.WifiOn != true, Tile("wifi")); return;
            case "bluetooth": Flip(Radios.Bluetooth, _knows?.BlueOn != true, Tile("bluetooth")); return;
            case "sound": Audio.Mute(Audio.Read() is { Muted: false }); Changed?.Invoke(); break;
            case "night": Theme.Set(p => p.Night = !p.Night); NightLight.Apply(); break;
            case "mic": Audio.MuteMic(Audio.MicMuted() == false); break;
            case "dark": Switches.Dark = !Switches.Dark; break;
            case "awake": Switches.Awake = !Switches.Awake; break;
            case "hide": BarWindow.AutoHide(!Theme.Now.AutoHide); break;
            case "flight": bool on = _knows is { WifiOn: not true, BlueOn: not true }; Tile("flight")?.Say(on ? "Turning off…" : "Turning on…"); await Radios.Set(Radios.Wifi, on); await Radios.Set(Radios.Bluetooth, on); await Task.Delay(700); Changed?.Invoke(); break;
            case "snip": Leave(() => Shell.Open("ms-screenclip:")); return;
            case "project": Leave(() => BarWindow.Win((byte)'P')); return;
            case "cast": Leave(() => BarWindow.Win((byte)'K')); return;
            case "clipboard": Leave(() => BarWindow.Win((byte)'V')); return;
            case "emoji": Leave(() => BarWindow.Win(0xBE)); return;
            case "keys": Leave(() => Shell.Open("osk.exe")); return;
            case "calculator": Leave(() => Shell.Open("calc.exe")); return;
            case "files": Leave(() => Shell.Open("explorer.exe")); return;
            case "lock": Leave(Menus.Lock); return;
            case "desktop": ShowDesktop(); return;
            case "monitor": OpenMonitor(); return;
        }
        Refresh();
    }

    // ---- arranging them ----

    /// <summary>Opens, or is open already, ready to be arranged.</summary>
    internal void Arranging() { if (IsUp) Edit(true); else _wantsEdit = true; }
    private void Edit(bool on) { if (_editing == on) return; _editing = on; Build(); Refresh(); if (IsUp) Motion.In(on ? EditBox : SliderBox, 0, 12, 240); }
    private void OnEdit(object s, RoutedEventArgs e) => Edit(!_editing);
    private void OnReset(object s, RoutedEventArgs e) { Theme.Set(p => { p.Tiles = null; p.QuickHides = new(); }); Build(); Refresh(); }
    private void Keep() { var all = Tiles.Children.OfType<QuickTile>().Select(t => t.Entry).ToList(); Theme.Set(p => p.Tiles = all); }

    /// <summary>Makes a change, and lets all tiles glide to their new places.</summary>
    private void Flow(Action change)
    {
        var before = Tiles.Children.OfType<QuickTile>().ToDictionary(t => t.Kind.Id, At); change(); Keep(); Tiles.UpdateLayout();
        foreach (var t in Tiles.Children.OfType<QuickTile>()) if (before.TryGetValue(t.Kind.Id, out var old)) { var now = At(t); t.From(old.X - now.X, old.Y - now.Y); }
        FillChips();
        Point At(QuickTile t) { var slot = LayoutInformation.GetLayoutSlot(t); return slot.TopLeft; }
    }
    private void Resize(QuickTile tile) { bool small = !tile.Small; Flow(() => { Theme.Set(p => p.Tiles = Tiles.Children.OfType<QuickTile>().Select(t => t == tile ? TileKind.Entry(t.Kind.Id, small) : t.Entry).ToList()); Build(); }); }
    private void Add(string id) { Flow(() => { Theme.Set(p => p.Tiles = TileKind.Chosen.Append(id).ToList()); Build(); }); Refresh(); Dispatcher.BeginInvoke(TileScroll.ScrollToEnd, System.Windows.Threading.DispatcherPriority.Loaded); }

    private Button Chip(string text, string glyph, bool lit, Action act) => Chip(text, Glyphs.Get(glyph), lit, act);
    private Button Chip(string text, Geometry glyph, bool lit, Action act)
    {
        var icon = new System.Windows.Shapes.Path { Data = glyph, Style = (Style)FindResource("Line") };
        var b = new Button { Style = (Style)FindResource("Press"), Height = 36, Padding = new Thickness(12, 0, 14, 0), Margin = new Thickness(0, 0, 6, 6), Background = (Brush)FindResource(lit ? "Hover" : "Tile"), Content = new StackPanel { Orientation = Orientation.Horizontal, Children = { new Viewbox { Width = 14, Margin = new Thickness(0, 0, 8, 0), Child = icon }, new TextBlock { Text = text, FontSize = 13 } } } };
        System.Windows.Automation.AutomationProperties.SetName(b, text); b.Click += (_, _) => act(); return b;
    }
    private void FillChips()
    {
        Chips.Children.Clear(); Sections.Children.Clear(); var used = TileKind.Chosen.Select(TileKind.Plain).ToHashSet();
        foreach (var k in TileKind.All.Where(k => !used.Contains(k.Id))) Chips.Children.Add(Chip(k.Name, k.Glyph, false, () => Add(k.Id)));
        Button? apps = null; apps = Chip("App", "New", false, () => Menus.Open(Bar().Where(a => !TileKind.HasApp(a.Target)).Take(14).Select(a => new Line(a.Name, "Open", () => Add("app:" + a.Target))).DefaultIfEmpty(new Line("No other apps on the taskbar", "Info")), apps!, 4)); Chips.Children.Add(apps);
        foreach (var (id, name, icon) in new[] { ("volume", "Volume", Glyphs.Get("Sound")), ("brightness", "Brightness", Glyphs.Get("Brightness")), ("battery", "Battery", Glyphs.Battery(80, false)) })
        {
            bool on = !Theme.Now.QuickHides.Contains(id); var chip = Chip(name, icon, on, () => { Theme.Set(p => { if (!p.QuickHides.Remove(id)) p.QuickHides.Add(id); }); FillChips(); });
            chip.ToolTip = on ? "Shown" : "Hidden"; System.Windows.Automation.AutomationProperties.SetItemStatus(chip, (string)chip.ToolTip); if (id == "battery") ((Viewbox)((StackPanel)chip.Content).Children[0]).Width = 19; if (!on) ((UIElement)chip.Content).Opacity = 0.45; Sections.Children.Add(chip);
        }
    }

    private QuickTile? _held, _over; private Point _heldAt;
    private void Grab(object s, MouseButtonEventArgs e) { _held = (QuickTile)((FrameworkElement)s).Parent; _heldAt = e.GetPosition(Tiles); _over = null; ((UIElement)s).CaptureMouse(); }
    private void Drag(object s, MouseEventArgs e)
    {
        if (_held == null || e.LeftButton != MouseButtonState.Pressed) return;
        var p = e.GetPosition(Tiles); if (_held.Opacity == 1 && (p - _heldAt).Length < 6) return;
        _held.Opacity = 0.7; Panel.SetZIndex(_held, 1);
        var under = Tiles.Children.OfType<QuickTile>().FirstOrDefault(t => LayoutInformation.GetLayoutSlot(t).Contains(p));
        if (under == _held) _over = null; if (under == null || under == _held || under == _over) return;
        _over = under; int to = Tiles.Children.IndexOf(under); var held = _held; Flow(() => { Tiles.Children.Remove(held); Tiles.Children.Insert(to, held); }); Mouse.Capture((IInputElement)s);
    }
    private void LetGo(object s, MouseButtonEventArgs e) { if (_held != null) { _held.Opacity = 1; Panel.SetZIndex(_held, 0); } _held = _over = null; ((UIElement)s).ReleaseMouseCapture(); }

    private void Page(FrameworkElement page)
    {
        bool forward = page != Main;
        foreach (var p in new FrameworkElement[] { Main, Mixer, Devices }) p.Visibility = p == page ? Visibility.Visible : Visibility.Collapsed;
        _look.Stop(); _open = null;
        if (IsUp) Motion.In(page, forward ? 22 : -22, 0, 220); // forward comes from the right, back from the left
        if (page == Mixer) FillSound();
    }

    private void FillSound()
    {
        if (_sample)
        {
            Programs.ItemsSource = new[] { new ProgramVolume("Music", Icons.Get(Environment.ExpandEnvironmentVariables(@"%windir%\System32\notepad.exe")), 70, _ => { }) }; Silent.Visibility = Visibility.Collapsed; OutputList.Children.Clear();
            OutputList.Children.Add(Row(Glyphs.Get("Speaker"), "Speakers", null, true, () => { })); OutputList.Children.Add(Row(Glyphs.Get("Headphones"), "Headphones", null, false, () => { })); return;
        }
        var list = Audio.Programs().Select(p => new ProgramVolume(AppList.NameOf(p.Target), Icons.Get(p.Target), p.Percent, p.Set)).Take(5).ToList();
        Programs.ItemsSource = list;
        Silent.Visibility = list.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        OutputList.Children.Clear();
        foreach (var o in Outputs.Read())
            OutputList.Children.Add(Row(Glyphs.Get(o.Name.Contains("head", StringComparison.OrdinalIgnoreCase) ? "Headphones" : "Speaker"), o.Name, null, o.Used, () => { Outputs.Use(o.Id); FillSound(); Refresh(); Changed?.Invoke(); }));
    }

    /// <summary>One thing in a list: a network, a device. A tick marks the one in use.</summary>
    private Button Row(Geometry icon, string name, string? state, bool used, Action click, Func<Line[]>? menu = null, Geometry? behind = null)
    {
        var line = new DockPanel { LastChildFill = true };
        System.Windows.Shapes.Path Picture(Geometry g) => new() { Data = g, Style = (Style)FindResource("Line") };
        var sign = new Grid(); if (behind != null) { var faint = Picture(behind); faint.Opacity = 0.32; sign.Children.Add(faint); } sign.Children.Add(Picture(icon));
        var left = new Viewbox { Width = 19, Child = sign, Margin = new Thickness(0, 0, 13, 0) }; DockPanel.SetDock(left, Dock.Left); line.Children.Add(left);
        if (used) { var tick = new Viewbox { Width = 15, Child = Picture(Glyphs.Get("Check")) }; DockPanel.SetDock(tick, Dock.Right); line.Children.Add(tick); }
        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        words.Children.Add(new TextBlock { Text = name, TextTrimming = TextTrimming.CharacterEllipsis, FontWeight = used ? FontWeights.SemiBold : FontWeights.Normal });
        if (state != null) words.Children.Add(new TextBlock { Text = state, FontSize = 12, Foreground = (Brush)FindResource("Quiet") });
        line.Children.Add(words);
        var b = new Button { Style = (Style)FindResource("Press"), Height = state == null ? 42 : 52, Padding = new Thickness(12, 0, 12, 0), HorizontalContentAlignment = HorizontalAlignment.Stretch, Content = line };
        System.Windows.Automation.AutomationProperties.SetName(b, state == null ? name : $"{name}, {state}");
        b.Click += (_, _) => click();
        if (menu != null) b.MouseRightButtonUp += (_, e) => { e.Handled = true; Menus.Open(menu(), b, 4); };
        return b;
    }

    // ---- Wi-Fi and Bluetooth ----

    private int _kind;                 // whose page is open
    private string? _open, _problem;   // the network that asks for a password, and what went wrong
    private string? _working;          // the network or device something is being done with
    private bool _nearby;
    private readonly System.Windows.Threading.DispatcherTimer _look = new() { Interval = TimeSpan.FromSeconds(4) };

    private void OpenDevices(int kind)
    {
        _kind = kind; _problem = _working = null; _nearby = false;
        DevicesTitle.Text = kind == Radios.Wifi ? "Wi-Fi" : "Bluetooth"; System.Windows.Automation.AutomationProperties.SetName(Radio, DevicesTitle.Text + " on");
        _drawn = ""; DeviceList.Children.Clear(); DeviceNote.Visibility = DeviceMore.Visibility = Visibility.Collapsed;
        Page(Devices); _look.Start(); ShowDevices();
        if (kind == Radios.Wifi) Task.Run(Wireless.Scan);
    }
    private readonly HashSet<int> _busy = new();
    /// <summary>Switches one on or off from its tile, and says how it goes until Windows is done.</summary>
    private async void Flip(int kind, bool on, QuickTile? tile)
    {
        if (!_busy.Add(kind)) return;
        void Say(string text) { _says = text; Tile(tile?.Kind.Id ?? "")?.Say(text); }
        try
        {
            Say(on ? "Turning on…" : "Turning off…");
            if (await Radios.Set(kind, on) == null) { Say("Blocked by Windows"); await Task.Delay(1800); return; }
            for (int i = 0; i < 20; i++) // Wi-Fi also needs a moment to find its network again
            {
                await Task.Delay(400); var s = await Task.Run(Ask); Fill(s); bool now = (kind == Radios.Wifi ? s.WifiOn : s.BlueOn) == on;
                if (now && (kind != Radios.Wifi || !on || s.Wifi)) break;
                if (now) Say("Connecting…");
            }
        }
        finally { _busy.Remove(kind); Refresh(); Changed?.Invoke(); }
    }


    private int _asked;
    private async void ShowDevices()
    {
        int kind = _kind, turn = ++_asked;
        if (kind == Radios.Wifi) { var (on, state) = (await Radios.Read(kind), await Task.Run(Wireless.Read)); if (turn == _asked && Devices.IsVisible) FillWifi(on ?? state.Card, state); }
        else { bool nearby = _nearby; var (on, list) = (await Radios.Read(kind), await Task.Run(() => Clearbar.Bluetooth.Read(false))); if (turn == _asked && Devices.IsVisible) FillBlue(on, list, nearby); }
    }

    private void Note(string? text, string? more)
    {
        DeviceNote.Text = text ?? ""; DeviceNote.Visibility = text == null ? Visibility.Collapsed : Visibility.Visible;
        DeviceMoreText.Text = more ?? ""; DeviceMore.Visibility = more == null ? Visibility.Collapsed : Visibility.Visible;
    }

    private string _drawn = "";
    /// <summary>False when the page already shows just this. Rows made anew would lose a click that has begun.</summary>
    private bool News(string now) { if (_drawn == now) return false; _drawn = now; return true; }

    private bool _needsLocation;
    private void FillWifi(bool on, Wireless.State s)
    {
        if (_open != null) return; // somebody is typing
        if (!News($"wifi {on} {s.Card} {s.NeedsLocation} {s.Connected} {_working} {_problem} {string.Join("|", s.Networks.Select(n => (n.Name, n.Saved, n.Near, n.Security, n.Signal / 26)))}")) { Radio.IsEnabled = s.Card; Radio.IsChecked = on; return; }
        Radio.IsEnabled = s.Card; Radio.IsChecked = on; _needsLocation = s.NeedsLocation;
        DeviceList.Children.Clear();
        if (on) foreach (var n in s.Networks) DeviceList.Children.Add(NetworkRow(n, n.Name == s.Connected));
        Note(!s.Card ? "No Wi-Fi adapter found" : !on ? "Wi-Fi is turned off" : _problem ?? (s.NeedsLocation ? "Only saved networks are listed. Turn on location in Windows to see all networks." : null), on && s.NeedsLocation ? "Open location settings" : null);
    }

    private Button NetworkRow(Network n, bool used)
    {
        var icon = Glyphs.Get(!n.Near || n.Signal > 75 ? "Wifi" : n.Signal > 50 ? "Wifi3" : n.Signal > 25 ? "Wifi2" : "Wifi1");
        string state = _working == n.Name ? "Connecting…" : used ? "Connected" : !n.Near ? "Saved" : n.Saved ? "Saved" : n.Locked ? "Secured" : "Open";
        Line[] Choices() => new[] { used ? new Line("Disconnect", "Close", () => Leave()) : new Line("Connect", "Wifi", () => Join(n)), n.Saved ? new Line("Forget", "Unpin", () => { Wireless.Forget(n.Profile); ShowDevices(); }) : Line.Rule }.Where(l => l != Line.Rule).ToArray();
        Button row = null!;
        return row = Row(icon, n.Name, state, used, () => { if (used) Menus.Open(Choices(), row, 4); else Join(n); }, Choices, Glyphs.Get("Wifi"));
    }
    private async void Leave() { await Task.Run(Wireless.Disconnect); await Task.Delay(400); ShowDevices(); Refresh(); Changed?.Invoke(); }

    private void Join(Network n)
    {
        if (_working != null) return;
        if (n.Work && !n.Saved) { Settings("network-wifi"); return; } // user names and certificates: only Windows' own page asks for these
        if (n.Locked && !n.Saved) AskPassword(n); else Connect(n, null);
    }

    private async void Connect(Network n, string? password)
    {
        _open = null; _problem = null; _working = n.Name; ShowDevices();
        var problem = await Task.Run(() => Wireless.Connect(n, password));
        _working = null; _problem = problem; ShowDevices(); Refresh(); Changed?.Invoke();
    }

    private void AskPassword(Network n)
    {
        _open = n.Name; _drawn = ""; DeviceList.Children.Clear();
        DeviceList.Children.Add(Row(Glyphs.Get("Wifi"), n.Name, "Password", false, () => { }));
        var box = new System.Windows.Controls.PasswordBox { Style = (Style)FindResource("Field"), Margin = new Thickness(12, 4, 12, 8) };
        System.Windows.Automation.AutomationProperties.SetName(box, "Password");
        var words = new UniformGrid { Columns = 2, Margin = new Thickness(8, 0, 8, 4) };
        Button Choice(string text, Action act) { var b = new Button { Style = (Style)FindResource("Press"), Height = 38, Margin = new Thickness(4, 0, 4, 0), Background = (Brush)FindResource("Tile"), Content = new TextBlock { Text = text } }; b.Click += (_, _) => act(); return b; }
        void Go() { if (box.Password.Length > 0) Connect(n, box.Password); }
        words.Children.Add(Choice("Cancel", () => { _open = null; ShowDevices(); })); words.Children.Add(Choice("Connect", Go));
        box.KeyDown += (_, e) => { if (e.Key == System.Windows.Input.Key.Enter) { e.Handled = true; Go(); } };
        DeviceList.Children.Add(box); DeviceList.Children.Add(words); Note(null, null);
        Dispatcher.BeginInvoke(() => box.Focus(), System.Windows.Threading.DispatcherPriority.Input);
    }

    private void FillBlue(bool? on, List<BlueDevice> list, bool nearby)
    {
        Radio.IsEnabled = on != null; Radio.IsChecked = on == true;
        if (!News($"blue {on} {nearby} {_working} {_problem} {string.Join("|", list.Concat(_found))}")) return;
        DeviceList.Children.Clear();
        if (on == true) foreach (var d in list.Concat(_found.Where(f => list.All(l => l.Address != f.Address)))) DeviceList.Children.Add(DeviceRow(d));
        Note(on == null ? "No Bluetooth adapter found" : on == false ? "Bluetooth is turned off" : _problem ?? (DeviceList.Children.Count == 0 ? "No paired devices" : null), on == true ? nearby ? "Searching for devices…" : "Add a device" : null);
    }

    private List<BlueDevice> _found = new();
    private Button DeviceRow(BlueDevice d)
    {
        string state = _working == d.Name ? "Please wait…" : d.Connected ? "Connected" : d.Paired ? "Paired" : "New";
        Line[] Choices() => d.Paired ? new[] { new Line("Remove", "Unpin", () => Do(d, () => { Clearbar.Bluetooth.Remove(d); return null; })) } : new[] { new Line("Pair", "Bluetooth", () => Pair(d)) };
        return Row(Glyphs.Get(d.Sound ? "Headphones" : "Bluetooth"), d.Name, state, d.Connected, () =>
        {
            if (!d.Paired) Pair(d);
            else if (d.Sound) Do(d, () => Outputs.Bluetooth(d.Name, !d.Connected) ? null : "Unable to connect to this device");
            else { _problem = d.Connected ? null : "Turn on the device and it will connect automatically"; ShowDevices(); }
        }, Choices);
    }
    private void Pair(BlueDevice d) { var owner = new System.Windows.Interop.WindowInteropHelper(this).Handle; Do(d, () => Clearbar.Bluetooth.Pair(d, owner) ? null : "Unable to pair with this device"); }
    private async void Do(BlueDevice d, Func<string?> act)
    {
        if (_working != null) return;
        _problem = null; _working = d.Name; ShowDevices();
        var problem = await Task.Run(act); await Task.Delay(1200); // Windows needs a moment to notice
        _working = null; _problem = problem; ShowDevices(); Refresh();
    }

    private async void OnRadio(object s, RoutedEventArgs e)
    {
        bool on = Radio.IsChecked == true; Radio.IsEnabled = false;
        if (await Radios.Set(_kind, on) == null) _problem = "Windows blocked this change"; else _problem = null;
        await Task.Delay(700); ShowDevices(); Refresh(); Changed?.Invoke();
    }

    private async void OnDeviceMore(object s, RoutedEventArgs e)
    {
        if (_kind == Radios.Wifi) { if (_needsLocation) Settings("privacy-location"); return; }
        if (_nearby) return;
        _nearby = true; _found = new(); ShowDevices();
        _found = await Task.Run(() => Clearbar.Bluetooth.Read(true));
        _nearby = false; ShowDevices();
    }

    private void Settings(string page) { Dismiss(false); Shell.Open("ms-settings:" + page); }
    private void OnWarm(object s, RoutedPropertyChangedEventArgs<double> e) { if (_filling) return; Theme.Set(p => p.Warmth = (int)e.NewValue); WarmText.Text = (int)e.NewValue + "%"; NightLight.Apply(); }
    /// <summary>Opens clearbar's own settings.</summary>
    internal Action OpenSettings { get; set; } = () => { };
    private void OnAll(object s, RoutedEventArgs e) => OpenSettings();
    private void OnMixer(object s, RoutedEventArgs e) => Page(Mixer);
    private void OnBack(object s, RoutedEventArgs e) => Page(Main);
    private void OnPower(object s, RoutedEventArgs e) => Menus.Open(Menus.Power(), PowerButton, 8);
    private void OnVolume(object s, RoutedPropertyChangedEventArgs<double> e) { if (_filling) return; Audio.Set((int)e.NewValue); VolumeText.Text = (int)e.NewValue + "%"; Changed?.Invoke(); }
    private void OnBright(object s, RoutedPropertyChangedEventArgs<double> e) { if (_filling) return; Brightness.Set((int)e.NewValue); BrightText.Text = (int)e.NewValue + "%"; }
}
