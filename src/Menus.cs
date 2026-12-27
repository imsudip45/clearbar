using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Media;

namespace Clearbar;

/// <summary>One line of a menu. No text means a dividing line.</summary>
internal sealed record Line(string Text, string? Icon = null, Action? Run = null, Line[]? Sub = null, bool Checked = false, string? Keys = null, Brush? Swatch = null)
{
    public static readonly Line Rule = new("");
}

internal static class Menus
{
    [DllImport("user32")] private static extern bool LockWorkStation();
    [DllImport("wtsapi32")] private static extern bool WTSDisconnectSession(IntPtr server, int session, bool wait);
    [DllImport("user32")] private static extern bool ExitWindowsEx(uint how, uint why);
    [DllImport("powrprof")] private static extern bool SetSuspendState(bool hibernate, bool force, bool noWake);

    // ---- the menus ----

    public static Line[] ForBar(string searchKeys, Action search, Action<int> options, Action monitor, Action quit) => new[]
    {
        new Line("Search", "Search", search, Keys: searchKeys),
        Line.Rule,
        new Line("Themes", "Packs", () => options(OptionsPanel.PacksTab)),
        new Line("Components", "New", () => options(OptionsPanel.PartsTab)),
        new Line("Settings", "Settings", () => options(OptionsPanel.LookTab)),
        Line.Rule,
        new Line("Automatically hide", "Down", () => BarWindow.AutoHide(!Theme.Now.AutoHide), Checked: Theme.Now.AutoHide),
        Taskbar.Replaced ? new Line("Show Windows taskbar", "Taskbar", () => Taskbar.ShowFor(15)) : new Line("Replace Windows taskbar", "Taskbar", () => Taskbar.Switch(true)),
        Line.Rule,
        new Line("Windows settings", "Display", () => Shell.Open("ms-settings:")),
        new Line("System monitor", "TaskManager", monitor),
        new Line("Power", "Power", Sub: Power()),
        Line.Rule,
        new Line("Quit", "Close", quit)
    };

    /// <summary>The menu at the left end of the line at the top.</summary>
    public static IEnumerable<Line> ForLogo(Line[] bar, Action desktop) => new[] { new Line("About this PC", "Info", () => Shell.Open("ms-settings:about")), new Line("Show desktop", "Display", desktop), Line.Rule }.Concat(bar);

    internal static void Lock() => LockWorkStation();

    /// <summary>A right-click on the Start button.</summary>
    public static Line[] ForStart(Action run) => new[]
    {
        new Line("Terminal", "Window", () => Shell.Open("wt.exe")),
        new Line("Task Manager", "TaskManager", () => Shell.Open("taskmgr.exe")),
        new Line("File Explorer", "Folder", () => Shell.Open("explorer.exe")),
        new Line("Run", "Open", run),
        Line.Rule,
        new Line("Installed apps", "Settings", () => Shell.Open("ms-settings:appsfeatures")),
        new Line("Device Manager", "Devices", () => Shell.Open("devmgmt.msc")),
        new Line("Disk Management", "Disk", () => Shell.Open("diskmgmt.msc")),
        new Line("About this PC", "Info", () => Shell.Open("ms-settings:about")),
        Line.Rule,
        new Line("Power", "Power", Sub: Power())
    };

    public static Line[] ForUnknown(TrayIcon i)
    {
        var lines = new List<Line>();
        if (i.IsUpdate) lines.Add(new Line("Windows Update", "Restart", () => Shell.Open("ms-settings:windowsupdate")));
        else lines.AddRange(SearchIndex.Named(i.Label.Split(' ')[0]).Select(a => new Line(a.Name, "Open", () => Shell.Open(a.Target))));
        if (Taskbar.Replaced) { if (lines.Count > 0) lines.Add(Line.Rule); lines.Add(new Line("Show Windows taskbar", "Taskbar", () => Taskbar.ShowFor(15))); }
        if (lines.Count == 0) lines.Add(new Line(i.Label));
        return lines.ToArray();
    }

    /// <summary>Nothing is forced: a program with unsaved work can still hold a restart up and ask.</summary>
    public static Line[] Power() => new[]
    {
        new Line("Lock", "Lock", () => LockWorkStation()),
        new Line("Switch user", "SwitchUser", () => WTSDisconnectSession(IntPtr.Zero, -1, false)),
        new Line("Sign out", "SignOut", () => ExitWindowsEx(0, 0)),
        Line.Rule,
        new Line("Sleep", "Sleep", () => SetSuspendState(false, false, false)),
        new Line("Restart", "Restart", () => Process.Start("shutdown.exe", "/r /t 0")),
        new Line("Shut down", "Power", () => Process.Start("shutdown.exe", "/s /t 0"))
    };

    public static Line[] ForApp(AppItem app, Action pin)
    {
        var lines = new List<Line>();
        lines.AddRange(Windows(app));
        if (app.Running) lines.Add(Line.Rule);
        lines.Add(new Line(app.Running ? "New window" : "Open", app.Running ? "New" : "Open", () => Shell.Open(app.Target)));
        lines.Add(new Line(app.Pinned ? "Unpin" : "Pin", app.Pinned ? "Unpin" : "Pin", pin));
        lines.Add(new Line("Show in quick settings", "Options", () => TileKind.SwitchApp(app.Target), Checked: TileKind.HasApp(app.Target)));
        if (File.Exists(app.Target))
            lines.Add(new Line("More", "More", Sub: new[]
            {
                new Line("Run as administrator", "Admin", () => { try { if (Packaged.Is) ByExplorer.Start(app.Target, verb: "runas"); else Process.Start(new ProcessStartInfo(app.Target) { UseShellExecute = true, Verb = "runas" }); } catch { /* declined */ } }),
                new Line("Open file location", "Folder", () => Shell.Reveal(app.Target))
            }));
        if (app.Running)
        {
            lines.Add(Line.Rule);
            lines.Add(new Line(app.Windows.Count > 1 ? "Close all" : "Close", "Close", () => { foreach (var h in app.Windows.ToList()) Shell.Close(h); }));
        }
        return lines.ToArray();
    }

    public static IEnumerable<Line> Windows(AppItem app) => app.Windows.Select(h =>
    {
        var title = Native.Text(h);
        return new Line(title.Length > 46 ? title[..44].TrimEnd() + "…" : title, "Window", () => Shell.Show(h), Checked: app.Active && h == Native.GetForegroundWindow());
    });

    internal static FrameworkElement Picture(IEnumerable<Line> lines) => MenuWindow.Picture(lines);
    public static bool IsOpen => MenuWindow.IsOpen;
    /// <summary>What the open menu belongs to, or belonged to until a moment ago.</summary>
    public static FrameworkElement? From => MenuWindow.From;
    public static bool JustClosed(FrameworkElement from) => MenuWindow.From == from && Environment.TickCount64 - MenuWindow.ClosedAt < 220;
    public static void Close() => MenuWindow.CloseAll();
    public static void Prepare() => MenuWindow.Prepare(ForBar("Alt+Space", () => { }, _ => { }, () => { }, () => { }));
    public static void Open(IEnumerable<Line> lines, FrameworkElement at, double gap = 16) => MenuWindow.Open(lines, at, gap);
}
