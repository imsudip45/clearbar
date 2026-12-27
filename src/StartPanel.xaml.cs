using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

namespace Clearbar;

/// <summary>What the Start button opens: your programs, the files you used last, and the way out.</summary>
public partial class StartPanel : PanelWindow
{
    [DllImport("secur32", CharSet = CharSet.Unicode)] private static extern bool GetUserNameExW(int format, StringBuilder name, ref int size);

    internal Func<IEnumerable<AppItem>> Bar { get; set; } = () => Array.Empty<AppItem>();
    /// <summary>Opens the search with what has been typed so far.</summary>
    internal Action<string> Search { get; set; } = _ => { };
    internal Action<string> PinToBar { get; set; } = _ => { };
    private bool _sample;

    public StartPanel()
    {
        InitializeComponent();
        PreviewTextInput += (_, e) => { if (e.Text.Length == 0 || char.IsControl(e.Text[0])) return; e.Handled = true; Search(e.Text); };
        SearchIndex.AppsLoaded += () => Dispatcher.BeginInvoke(Fill, System.Windows.Threading.DispatcherPriority.ApplicationIdle);
    }

    protected override void Warm() { Who(); Fill(); LookRecent(); }
    protected override void Opening() { Page(false, false); PinScroll.ScrollToTop(); Fill(); LookRecent(); SearchIndex.LoadApps(); }
    protected override void Opened() { Focusable = true; Focus(); }
    protected override bool Back() { if (!Everything.IsVisible) return false; Page(false, true); return true; }

    // ---- what it shows ----

    private List<Result> Pinned() => Theme.Now.StartPins is { } own ? own.Select(SearchIndex.Get).OfType<Result>().ToList() : SearchIndex.Suggested(Bar(), 18);

    private void Fill()
    {
        if (_sample) return;
        var pins = Pinned();
        if (Pins.ItemsSource is not List<Result> now || !now.Select(r => r.Target).SequenceEqual(pins.Select(r => r.Target))) Pins.ItemsSource = pins;
        if (Everything.IsVisible) FillAll();
    }

    private void FillAll()
    {
        string last = "";
        AllApps.ItemsSource = SearchIndex.Apps.Select(a => { var letter = Letter(a.Name); var r = a.In(letter == last ? null : letter); last = letter; return r; }).ToList();
        static string Letter(string name) => name.Length > 0 && char.IsLetter(name[0]) ? char.ToUpper(name[0]).ToString() : "#";
    }

    private void Page(bool all, bool move)
    {
        if (all) FillAll();
        Home.Visibility = all ? Visibility.Collapsed : Visibility.Visible; Everything.Visibility = all ? Visibility.Visible : Visibility.Collapsed;
        if (move) Motion.In(all ? Everything : Home, all ? 26 : -26, 0, 220);
    }

    private void Who()
    {
        var name = new StringBuilder(256); int size = 256; const int display = 3;
        Who(GetUserNameExW(display, name, ref size) && name.Length > 0 ? name.ToString() : Environment.UserName);
        try
        {
            var sid = System.Security.Principal.WindowsIdentity.GetCurrent().User?.Value;
            using var k = Registry.LocalMachine.OpenSubKey($@"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{sid}");
            if (k?.GetValue("Image96") is not string file || !File.Exists(file)) return;
            var picture = new BitmapImage(); picture.BeginInit(); picture.CacheOption = BitmapCacheOption.OnLoad; picture.DecodePixelWidth = 96; picture.UriSource = new Uri(file); picture.EndInit(); picture.Freeze();
            Face.Background = new ImageBrush(picture) { Stretch = Stretch.UniformToFill }; Initial.Text = "";
        }
        catch (Exception e) { Log.Write("account picture", e); }
    }
    private void Who(string name) { UserName.Text = name; Initial.Text = name[..1].ToUpper(); }

    // ---- files used last, from the list Windows keeps ----

    private bool _looking;
    private void LookRecent()
    {
        if (_looking || _sample) return;
        _looking = true;
        ShellThread.Run(() =>
        {
            var found = new List<Result>();
            try
            {
                bool wanted = Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackDocs", 1) is not 0; // a setting of Windows
                if (wanted)
                {
                    dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
                    foreach (var link in new DirectoryInfo(Environment.GetFolderPath(Environment.SpecialFolder.Recent)).EnumerateFiles("*.lnk").OrderByDescending(f => f.LastWriteTimeUtc).Take(40))
                    {
                        string file = shell.CreateShortcut(link.FullName).TargetPath;
                        if (file.Length < 4 || file.StartsWith(@"\\") || !File.Exists(file) || found.Any(f => f.Target.Equals(file, StringComparison.OrdinalIgnoreCase))) continue; // a network may be slow to answer
                        found.Add(new Result(Path.GetFileName(file), When(link.LastWriteTime), Kind.File, file, file));
                        if (found.Count == 4) break;
                    }
                }
            }
            catch (Exception e) { Log.Write("recent files", e); }
            Dispatcher.BeginInvoke(() => { _looking = false; ShowRecent(found); });
        });
    }

    private void ShowRecent(List<Result> found)
    {
        RecentBox.Visibility = found.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
        PinScroll.Height = found.Count == 0 ? 436 : 294;
        if (Recent.ItemsSource is not List<Result> now || !now.Select(r => (r.Target, r.Detail)).SequenceEqual(found.Select(r => (r.Target, r.Detail)))) Recent.ItemsSource = found;
    }

    private static string When(DateTime t) => t.Date == DateTime.Today ? t.ToString("t") : t.Date == DateTime.Today.AddDays(-1) ? "Yesterday" : t.ToString("d MMMM");

    internal void Sample(List<Result> programs)
    {
        _sample = true; Who("Alex"); Pins.ItemsSource = programs;
        var folder = Environment.ExpandEnvironmentVariables(@"%windir%\win.ini");
        ShowRecent(new() { new("Trip plan.docx", "10:02", Kind.File, "a", folder), new("Budget.xlsx", "Yesterday", Kind.File, "b", folder), new("Notes.txt", "Yesterday", Kind.File, "c", folder), new("Poster.png", "21 December", Kind.File, "d", folder) });
    }

    // ---- what it does ----

    private void OnOpen(object sender, RoutedEventArgs e)
    {
        var r = (Result)((FrameworkElement)sender).DataContext;
        Dismiss(false); if (r.Kind == Kind.App) Theme.Remember(r.Target); Shell.Open(r.Target);
    }

    private void OnMenu(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true; var at = (FrameworkElement)sender; var r = (Result)at.DataContext;
        var lines = new List<Line> { new("Open", "Open", () => { Dismiss(false); if (r.Kind == Kind.App) Theme.Remember(r.Target); Shell.Open(r.Target); }) };
        if (r.Kind == Kind.File) lines.Add(new("Open file location", "Folder", () => { Dismiss(false); Shell.Reveal(r.Target); }));
        else
        {
            bool pinned = Pinned().Any(p => p.Target == r.Target);
            lines.Add(pinned ? new("Unpin from Start", "Unpin", () => Pin(l => l.Remove(r.Target))) : new("Pin to Start", "Pin", () => Pin(l => l.Add(r.Target))));
            if (pinned) lines.Add(new("Move to front", "Up", () => Pin(l => { l.Remove(r.Target); l.Insert(0, r.Target); })));
            if (r.Target.Contains('!')) lines.Add(new("Pin to taskbar", "Taskbar", () => PinToBar(r.Target)));
        }
        Menus.Open(lines, at, 4);
    }
    /// <summary>The first change makes the list your own; until then it follows what you use.</summary>
    private void Pin(Action<List<string>> change) { var list = Pinned().Select(p => p.Target).ToList(); change(list); Theme.Set(p => p.StartPins = list); Fill(); }

    private void OnSearch(object s, RoutedEventArgs e) => Search("");
    private void OnAll(object s, RoutedEventArgs e) => Page(true, true);
    private void OnBack(object s, RoutedEventArgs e) => Page(false, true);
    private void OnPower(object s, RoutedEventArgs e) => Menus.Open(Menus.Power(), PowerButton);
    private void OnUser(object s, RoutedEventArgs e) => Menus.Open(Menus.Power().TakeWhile(l => l.Text.Length > 0), UserButton);
    private void Go(string target) { Dismiss(false); Shell.Open(target); }
    private void OnSettings(object s, RoutedEventArgs e) => Go("ms-settings:");
    private void OnDocuments(object s, RoutedEventArgs e) => Go(Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments));
    private void OnDownloads(object s, RoutedEventArgs e) => Go("shell:Downloads");
}
