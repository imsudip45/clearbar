using System.Windows;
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
    public QuickPanel() { InitializeComponent(); Refresh(); }

    protected override Point Place(Rect island) => new(island.Right - Width + Air, island.Top - 12 + Air - Height);
    protected override async void Opening()
    {
        Page(false); Refresh();
        var b = await Brightness.Read();
        BrightBox.Visibility = b == null ? Visibility.Collapsed : Visibility.Visible;
        if (b is { } v) { _filling = true; Bright.Value = v; BrightText.Text = v + "%"; _filling = false; }
    }
    protected override void Opened() => Volume.Focus();
    protected override bool Back() { if (!Mixer.IsVisible) return false; Page(false); return true; }

    private sealed record State(bool Wifi, bool Cable, bool Bluetooth, (int Percent, bool Muted)? Sound, (int Percent, bool Charging)? Battery);
    private static State Ask() { var (wifi, cable) = Machine.Network(); return new(wifi, cable, Machine.Bluetooth(), Audio.Read(), Machine.Battery()); }

    /// <summary>Asking Windows takes a moment, so the panel opens with what it knew and is set right as soon as the answers are in.</summary>
    private async void Refresh() => Fill(await Task.Run(Ask));

    private void Fill(State s)
    {
        _filling = true;
        Wifi.IsChecked = s.Wifi; WifiText.Text = s.Wifi ? "Connected" : s.Cable ? "Ethernet" : "Offline";
        Blue.IsChecked = s.Bluetooth; BlueText.Text = s.Bluetooth ? "On" : "Off";
        Night.IsChecked = false;
        var a = s.Sound;
        Sound.IsEnabled = Volume.IsEnabled = a != null;
        Sound.IsChecked = a is { Muted: false }; SoundText.Text = a == null ? "No device" : a.Value.Muted ? "Muted" : "On";
        Sound.Tag = a is var (level, muted) ? Glyphs.Volume(level, muted) : Glyphs.Get("Mute");
        if (!Volume.IsMouseCaptureWithin) { Volume.Value = a?.Percent ?? 0; VolumeText.Text = (a?.Percent ?? 0) + "%"; }
        BatteryBox.Visibility = s.Battery == null ? Visibility.Collapsed : Visibility.Visible;
        if (s.Battery is var (p, charging)) { BatteryText.Text = p + "%"; BatteryIcon.Data = Glyphs.Battery(p, charging); }
        _filling = false;
    }

    private void Page(bool mixer)
    {
        Main.Visibility = mixer ? Visibility.Collapsed : Visibility.Visible;
        Mixer.Visibility = mixer ? Visibility.Visible : Visibility.Collapsed;
        if (IsUp) Motion.In(mixer ? Mixer : Main, mixer ? 22 : -22, 0, 220); // forward comes from the right, back from the left
        if (!mixer) return;
        var list = Audio.Programs().Select(p => new ProgramVolume(AppList.NameOf(p.Target), Icons.Get(p.Target), p.Percent, p.Set)).Take(6).ToList();
        Programs.ItemsSource = list;
        Silent.Visibility = list.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void Settings(string page) { Dismiss(false); Shell.Open("ms-settings:" + page); }
    private void OnWifi(object s, RoutedEventArgs e) => Settings("network-wifi");
    private void OnBluetooth(object s, RoutedEventArgs e) => Settings("bluetooth");
    private void OnNight(object s, RoutedEventArgs e) => Settings("nightlight");
    private void OnSoundSettings(object s, RoutedEventArgs e) => Settings("sound");
    private void OnAll(object s, RoutedEventArgs e) => Settings("");
    private void OnMixer(object s, RoutedEventArgs e) => Page(true);
    private void OnBack(object s, RoutedEventArgs e) => Page(false);
    private void OnPower(object s, RoutedEventArgs e) => Menus.Open(Menus.Power(), PowerButton, 8);
    private void OnSound(object s, RoutedEventArgs e) { Audio.Mute(Sound.IsChecked != true); Refresh(); Changed?.Invoke(); }
    private void OnVolume(object s, RoutedPropertyChangedEventArgs<double> e) { if (_filling) return; Audio.Set((int)e.NewValue); VolumeText.Text = (int)e.NewValue + "%"; Changed?.Invoke(); }
    private void OnBright(object s, RoutedPropertyChangedEventArgs<double> e) { if (_filling) return; Brightness.Set((int)e.NewValue); BrightText.Text = (int)e.NewValue + "%"; }
}
