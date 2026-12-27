using System.ComponentModel;
using System.Globalization;
using System.Windows.Media;

namespace Clearbar;

public enum Kind { App, Setting, File, Folder, Sum, Web }

public sealed class Result(string name, string detail, Kind kind, string target, string iconPath) : INotifyPropertyChanged
{
    public string Name => name;
    public string Detail => detail;
    public Kind Kind => kind;
    public string Target => target;
    /// <summary>The heading above the first result of a group.</summary>
    public string? Section { get; set; }
    public bool Drawn => kind is Kind.Sum or Kind.Web;
    private ImageSource? _icon; private bool _asked;
    public event PropertyChangedEventHandler? PropertyChanged;
    public ImageSource? Icon
    {
        get
        {
            if (_asked || Drawn) return _icon;
            _asked = true;
            if (Icons.TryGet(iconPath, out var ready)) return _icon = ready;
            Task.Run(() => { _icon = Icons.Get(iconPath); PropertyChanged?.Invoke(this, new(nameof(Icon))); });
            return null;
        }
    }
    public Result In(string? section) => new(name, detail, kind, target, iconPath) { Section = section };
}

internal static class SearchIndex
{
    private static volatile List<Result> _apps = new();
    public static event Action? AppsLoaded;

    private const string Gear = @"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
    private static readonly List<Result> Settings = new (string, string)[]
    {
        ("Wi-Fi", "network-wifi"), ("Bluetooth", "bluetooth"), ("Display", "display"), ("Night light", "nightlight"), ("Sound", "sound"),
        ("Notifications", "notifications"), ("Focus", "quiethours"), ("Battery", "powersleep"), ("Storage", "storagesense"), ("Wallpaper", "personalization-background"),
        ("Colours", "colors"), ("Taskbar", "taskbar"), ("Installed apps", "appsfeatures"), ("Default apps", "defaultapps"), ("Date & time", "dateandtime"),
        ("Language", "regionlanguage"), ("Mouse", "mousetouchpad"), ("Printers", "printers"), ("VPN", "network-vpn"), ("Windows Update", "windowsupdate"), ("About", "about")
    }.Select(s => new Result(s.Item1, "Settings", Kind.Setting, "ms-settings:" + s.Item2, Gear)).ToList();

    private static long _loadedAt = -100000; private static int _loading;
    public static void LoadApps()
    {
        if (Environment.TickCount64 - _loadedAt < 20000 || Interlocked.Exchange(ref _loading, 1) == 1) return;
        ShellThread.Run(() =>
        {
            try
            {
                var list = new List<Result>();
                dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application")!)!;
                dynamic items = shell.NameSpace("shell:AppsFolder").Items();
                for (int i = 0, n = items.Count; i < n; i++)
                {
                    dynamic item = items.Item(i);
                    string name = item.Name, path = item.Path;
                    if (path.StartsWith("http", StringComparison.OrdinalIgnoreCase)) continue;
                    var target = "shell:AppsFolder\\" + path;
                    list.Add(new Result(name, "App", Kind.App, target, target));
                }
                bool first = _apps.Count == 0;
                _apps = list.OrderBy(a => a.Name, StringComparer.CurrentCultureIgnoreCase).ToList();
                if (first) AppsLoaded?.Invoke();
                Task.Run(() => { foreach (var a in list) Icons.Get(a.Target); if (first) AppsLoaded?.Invoke(); }); // ready before they are needed
            }
            catch (Exception e) { Log.Write("app list", e); }
            finally { _loadedAt = Environment.TickCount64; Volatile.Write(ref _loading, 0); }
        });
    }

    public static List<Result> Apps => _apps;
    /// <summary>A program by what opens it. Null when it is no longer there.</summary>
    public static Result? Get(string target) => _apps.FirstOrDefault(a => a.Target.Equals(target, StringComparison.OrdinalIgnoreCase)) ?? (File.Exists(target) ? new Result(AppList.NameOf(target), "", Kind.App, target, target) : null);

    /// <summary>Apps whose name begins with a word, such as those of one maker.</summary>
    public static List<Result> Named(string word) => word.Length < 3 ? new() : _apps.Where(a => a.Name.StartsWith(word + " ", StringComparison.CurrentCultureIgnoreCase) || a.Name.Equals(word, StringComparison.CurrentCultureIgnoreCase)).Take(5).ToList();

    /// <summary>What you opened from here before, then what is on the bar.</summary>
    public static List<Result> Suggested(IEnumerable<AppItem> bar, int count) => Theme.Now.Recent
        .Select(r => _apps.FirstOrDefault(a => a.Target.Equals(r, StringComparison.OrdinalIgnoreCase))).OfType<Result>()
        .Concat(bar.Select(b => new Result(b.Name, "", Kind.App, b.Target, b.Target)))
        .Concat(new[] { "Settings", "Calculator", "Notepad", "Microsoft Store", "Photos", "Snipping Tool", "Terminal", "Paint" }.Select(n => _apps.FirstOrDefault(a => a.Name == n)).OfType<Result>())
        .DistinctBy(r => r.Name, StringComparer.CurrentCultureIgnoreCase).Take(count).ToList();

    /// <summary>Everything that matches, best first. All of it is in memory.</summary>
    public static List<Result> Find(string query)
    {
        query = query.Trim();
        var list = new List<Result>();
        if (query.Length == 0) return list;
        if (Calculator.Solve(query) is { } sum) list.Add(new Result(sum, query + " =", Kind.Sum, sum, "").In("Calculator"));

        var recent = Theme.Now.Recent;
        var ranked = _apps.Concat(Settings).Select(r => (r, rank: Rank(r.Name, query))).Where(x => x.rank < 9)
            .OrderBy(x => x.rank).ThenBy(x => recent.Contains(x.r.Target) ? 0 : 1).ThenBy(x => x.r.Kind).ThenBy(x => x.r.Name.Length).Select(x => x.r).ToList();
        var files = FileIndex.Find(query, 6);

        var top = list.Count == 0 && ranked.Count > 0 && Rank(ranked[0].Name, query) <= 2 ? ranked[0] : null;
        if (top != null) list.Add(top.In("Best match"));
        Group("Apps", ranked.Where(r => r.Kind == Kind.App && r != top).Take(top == null ? 5 : 4));
        Group("Settings", ranked.Where(r => r.Kind == Kind.Setting && r != top).Take(3));
        Group("Files", files.Select(f => new Result(Path.GetFileName(f.Path), Where(f.Path), f.Folder ? Kind.Folder : Kind.File, f.Path, f.Path)));
        list.Add(new Result(query, "Google", Kind.Web, "https://www.google.com/search?q=" + Uri.EscapeDataString(query), "").In("Web"));
        return list;

        void Group(string name, IEnumerable<Result> items) { bool first = true; foreach (var r in items) { list.Add(r.In(first ? name : null)); first = false; } }
    }

    private static readonly string Home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile) + "\\";
    private static string Where(string path)
    {
        var folder = Path.GetDirectoryName(path) ?? "";
        if ((folder + "\\").StartsWith(Home, StringComparison.OrdinalIgnoreCase)) folder = folder.Length < Home.Length ? "Home" : folder[Home.Length..];
        var parts = folder.Split('\\', StringSplitOptions.RemoveEmptyEntries);
        return parts.Length <= 3 ? string.Join(" › ", parts) : "… › " + string.Join(" › ", parts[^3..]);
    }

    private static int Rank(string name, string q)
    {
        if (name.Contains('-') && !q.Contains('-')) name = name.Replace("-", ""); // wifi finds Wi-Fi
        const StringComparison c = StringComparison.CurrentCultureIgnoreCase;
        if (name.Equals(q, c)) return 0;
        if (name.StartsWith(q, c)) return 1;
        if (name.Contains(" " + q, c)) return 2;
        if (q.Length is > 1 and < 6 && Initials(name).StartsWith(q, c)) return 3;
        return q.Length > 1 && name.Contains(q, c) ? 4 : 9;
    }
    private static string Initials(string name) => string.Concat(name.Split(' ', '-').Where(w => w.Length > 0).Select(w => w[0]));
}

/// <summary>Sums such as 12*(3+4) or 15% * 80.</summary>
internal static class Calculator
{
    public static string? Solve(string text)
    {
        var s = text.Replace(" ", "").Replace("×", "*").Replace("÷", "/").Replace("x", "*").TrimEnd('=');
        if (s.Length < 3 || s.Any(c => !char.IsDigit(c) && !"+-*/().,%^".Contains(c)) || !s.Any(char.IsDigit) || s.Skip(1).All(c => !"+-*/^%".Contains(c))) return null;
        int i = 0; s = s.Replace(",", "");
        try { double v = Add(); return i == s.Length && double.IsFinite(v) ? Math.Round(v, 10).ToString("#,0.##########", CultureInfo.CurrentCulture) : null; }
        catch { return null; }

        double Add() { double v = Times(); while (i < s.Length && s[i] is '+' or '-' && i < s.Length) v = s[i++] == '+' ? v + Times() : v - Times(); return v; }
        double Times() { double v = Power(); while (i < s.Length && s[i] is '*' or '/' && i < s.Length) v = s[i++] == '*' ? v * Power() : v / Power(); return v; }
        double Power() { double v = One(); if (i < s.Length && s[i] == '^') { i++; v = Math.Pow(v, Power()); } return v; }
        double One()
        {
            double v;
            if (s[i] == '-') { i++; return -Power(); }
            if (s[i] == '(') { i++; v = Add(); if (s[i++] != ')') throw new FormatException(); }
            else { int a = i; while (i < s.Length && (char.IsDigit(s[i]) || s[i] == '.')) i++; v = double.Parse(s[a..i], CultureInfo.InvariantCulture); }
            while (i < s.Length && s[i] == '%') { i++; v /= 100; }
            return v;
        }
    }
}
