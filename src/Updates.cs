using System.Diagnostics;
using System.Net.Http;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.Json;

namespace Clearbar;

/// <summary>
/// Looks once a day on clearbar's GitHub page for a newer version and for new packs. Nothing about you is sent.
/// The installed version can take an update by itself. The Store looks after its own version, and a copy built from the source stays as it is.
/// </summary>
internal static class Updates
{
#if FEED // only for trying out updates on one's own computer
    private const string Latest = "http://127.0.0.1:8765/latest.json", Catalogue = "http://127.0.0.1:8765/catalogue.json";
    private static bool Trusted(string url) => url.StartsWith("http://127.0.0.1:8765/", StringComparison.Ordinal);
#else
    private const string Latest = "https://api.github.com/repos/imsudip45/clearbar/releases/latest", Catalogue = "https://raw.githubusercontent.com/imsudip45/clearbar/main/packs/catalogue.json";
    private static bool Trusted(string url) => url.StartsWith("https://github.com/imsudip45/clearbar/releases/download/", StringComparison.Ordinal);
#endif
    private const string Page = "https://github.com/imsudip45/clearbar/releases/latest", File_ = "clearbar-setup.exe";
#if FEED
    private const int Away = 4, FirstLook = 6;
#else
    private const int Away = 300, FirstLook = 120; // seconds
#endif
    private const long Largest = 250_000_000;

    [DllImport("user32")] private static extern bool GetLastInputInfo(ref INPUT i);
    [StructLayout(LayoutKind.Sequential)] private struct INPUT { public int Size; public uint Time; }
    /// <summary>For how many seconds nobody has touched the mouse or the keyboard.</summary>
    public static double Idle { get { var i = new INPUT { Size = 8 }; GetLastInputInfo(ref i); return unchecked((uint)Environment.TickCount - i.Time) / 1000.0; } }

    public static readonly Version Mine = Clean(typeof(Updates).Assembly.GetName().Version!);
    private static Version Clean(Version v) => new(v.Major, v.Minor, Math.Max(0, v.Build));

    private enum Step { Nothing, Looking, Newest, Found, Loading, Ready, Failed }
    private static Step _step; private static Version? _new; private static string _ready = "", _url = "", _hash = ""; private static int _percent, _busy;
    private static DateTime _next = DateTime.MinValue;
    public static event Action? Changed;
    private static void Now(Step s) { _step = s; Changed?.Invoke(); }

    private static HttpClient Client() { var c = new HttpClient { Timeout = TimeSpan.FromMinutes(20) }; c.DefaultRequestHeaders.UserAgent.ParseAdd("clearbar"); return c; }

    /// <summary>The state in a few words, and what can be done about it.</summary>
    public static (string Text, string Act, Action? Run) Say()
    {
        if (Packaged.Is) return ("Updates are managed by the Microsoft Store", "Open Store", () => ByExplorer.Start("ms-windows-store://downloadsandupdates"));
        return _step switch
        {
            Step.Looking => ("Checking for updates…", "Check", null),
            Step.Newest => ("clearbar is up to date", "Check", () => Look(true)),
            Step.Found when !Packaged.Installed => ($"Version {_new} is available", "Download", () => Shell.Open(Page)),
            Step.Found => ($"Version {_new} is available", "Update", () => Load(true)),
            Step.Loading => ($"Downloading version {_new}, {_percent}%", "Update", null),
            Step.Ready => ($"Version {_new} is ready to install", "Restart now", Install),
            Step.Failed => ("Unable to check for updates. Try again later.", "Check", () => Look(true)),
            _ => ("", "Check", () => Look(true))
        };
    }

    /// <summary>Called every second by the bar. Looks two minutes after the start and then daily; installs once you are away.</summary>
    public static void Tick(bool free)
    {
        if (Packaged.Is) return;
        if (_next == DateTime.MinValue) _next = DateTime.UtcNow.AddSeconds(FirstLook);
        if (DateTime.UtcNow >= _next) { _next = DateTime.UtcNow.AddHours(24); Look(false); }
        if (_step == Step.Ready && Theme.Now.AutoUpdate && free && Idle > Away) Install();
    }

    public static async void Look(bool asked)
    {
        if (Interlocked.Exchange(ref _busy, 1) == 1) return;
        try
        {
            if (asked) Now(Step.Looking);
            using var c = Client();
            using var r = await c.GetAsync(Latest);
            if (r.StatusCode == System.Net.HttpStatusCode.NotFound) { Now(Step.Newest); return; } // nothing has been published yet
            r.EnsureSuccessStatusCode();
            using var doc = JsonDocument.Parse(await r.Content.ReadAsStringAsync()); var root = doc.RootElement;
            if (!Version.TryParse(root.GetProperty("tag_name").GetString()?.TrimStart('v'), out var v) || Clean(v) <= Mine) { Now(Step.Newest); return; }
            _new = Clean(v); _url = _hash = "";
            foreach (var a in root.GetProperty("assets").EnumerateArray())
                if (a.GetProperty("name").GetString() == File_ && a.TryGetProperty("digest", out var d) && d.GetString() is { } digest && digest.StartsWith("sha256:") && a.GetProperty("browser_download_url").GetString() is { } url && Trusted(url))
                    (_url, _hash) = (url, digest[7..]);
            Now(Step.Found);
        }
        catch (Exception e) when (e is HttpRequestException or TaskCanceledException) { if (asked) Now(Step.Failed); else _next = DateTime.UtcNow.AddHours(1); return; }
        catch (Exception e) { Log.Write("update", e); Now(Step.Failed); return; }
        finally { Interlocked.Exchange(ref _busy, 0); }
        if (Packaged.Installed && Theme.Now.AutoUpdate && _step == Step.Found && _new!.ToString() != Theme.Now.SkipVersion) Load(false);
    }

    private static async void Load(bool asked)
    {
        if (_url.Length == 0) { Shell.Open(Page); return; }
        if (Interlocked.Exchange(ref _busy, 1) == 1) return;
        try
        {
            _percent = 0; Now(Step.Loading);
            var folder = Path.Combine(Packaged.Folder, "update"); Directory.CreateDirectory(folder);
            var file = Path.Combine(folder, "new.exe");
            using (var c = Client())
            using (var r = await c.GetAsync(_url, HttpCompletionOption.ResponseHeadersRead))
            {
                r.EnsureSuccessStatusCode(); long size = r.Content.Headers.ContentLength ?? 0, done = 0;
                if (size > Largest) throw new InvalidDataException("too large");
                using var from = await r.Content.ReadAsStreamAsync(); using var to = File.Create(file); var part = new byte[131072];
                for (int n; (n = await from.ReadAsync(part)) > 0;)
                {
                    await to.WriteAsync(part.AsMemory(0, n)); done += n;
                    if (done > Largest) throw new InvalidDataException("too large");
                    int p = size > 0 ? (int)(done * 100 / size) : 0; if (p >= _percent + 5) { _percent = p; Changed?.Invoke(); }
                }
            }
            // It must be the very file GitHub says was published, and the version it claims to be.
            string hash; using (var s = File.OpenRead(file)) hash = Convert.ToHexString(await SHA256.HashDataAsync(s));
            if (!hash.Equals(_hash, StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException("the file is not the one that was published");
            if (!Version.TryParse(FileVersionInfo.GetVersionInfo(file).FileVersion, out var v) || Clean(v) != _new) throw new InvalidDataException("the file is another version");
            _ready = file; Now(Step.Ready);
        }
        catch (Exception e) { if (e is not (HttpRequestException or TaskCanceledException)) Log.Write("update", e); Now(asked ? Step.Failed : Step.Found); _next = DateTime.UtcNow.AddHours(3); return; }
        finally { Interlocked.Exchange(ref _busy, 0); }
        if (asked) Install();
    }

    private static void Install()
    {
        if (_step != Step.Ready || !Packaged.Installed) return;
        try { Installer.Swap(_ready); }
        catch (Exception e) { Log.Write("update", e); Now(Step.Failed); }
    }

    private static DateTime _packs = DateTime.MinValue;
    /// <summary>New packs come without a new version of clearbar.</summary>
    public static async void LookForPacks()
    {
        if (DateTime.UtcNow - _packs < TimeSpan.FromHours(6)) return;
        _packs = DateTime.UtcNow;
        try { using var c = Client(); c.MaxResponseContentBufferSize = 200_000; Packs.Take(await c.GetStringAsync(Catalogue)); }
        catch (Exception e) when (e is HttpRequestException or TaskCanceledException) { /* offline: those we have will do */ }
        catch (Exception e) { Log.Write("packs", e); }
    }
}
