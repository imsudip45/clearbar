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
    [DllImport("powrprof")] private static extern bool SetSuspendState(bool hibernate, bool force, bool noWake);

    // ---- the menus ----

    public static Line[] ForBar(string searchKeys, Action search, Action quit) => new[]
    {
        new Line("Search", "Search", search, Keys: searchKeys),
        Line.Rule,
        new Line("Appearance", "Appearance", Sub: new[]
        {
            new Line("Glass", "Glass", Sub: Theme.Glasses.Select(g => new Line(g.Name, Run: () => Theme.Set(p => p.Glass = g.Name), Checked: Theme.Now.Glass == g.Name)).ToArray()),
            new Line("Highlight", "Highlight", Sub: Theme.Highlights.Select(h => new Line(h.Name, Run: () => Theme.Set(p => p.Highlight = h.Name), Checked: Theme.Now.Highlight == h.Name, Swatch: Theme.Metal(h.Light, h.Colour))).ToArray()),
            new Line("Size", "Size", Sub: Theme.Sizes.Select(s => new Line(s.Name, Run: () => Theme.Set(p => p.Size = s.Name), Checked: Theme.Now.Size == s.Name)).ToArray()),
            new Line("Motion", "Motion", Sub: Theme.Motions.Select(m => new Line(m.Name, Run: () => Theme.Set(p => p.Motion = m.Name), Checked: Theme.Now.Motion == m.Name)).ToArray())
        }),
        new Line("Taskbar", "Taskbar", Sub: ForTaskbar().ToArray()),
        new Line("Start with Windows", "Start", () => Startup.Switch(!Startup.On), Checked: Startup.On),
        new Line("Settings", "Settings", Sub: new[]
        {
            Page("Network", "Wifi", "network"), Page("Bluetooth", "Bluetooth", "bluetooth"), Page("Sound", "Sound", "sound"), Page("Display", "Display", "display"),
            Page("Personalisation", "Personalise", "personalization"), Page("Taskbar", "Taskbar", "taskbar"), Line.Rule, Page("More", "Settings", "")
        }),
        new Line("Task Manager", "TaskManager", () => Shell.Open("taskmgr.exe")),
        new Line("Power", "Power", Sub: Power()),
        Line.Rule,
        new Line("Quit", "Close", quit)
    };

    private static IEnumerable<Line> ForTaskbar()
    {
        yield return new Line("Replace taskbar", Run: () => Taskbar.Switch(!Taskbar.Wanted), Checked: Taskbar.Wanted);
        yield return new Line("Tray icons", Run: () => Tray.Switch(!Tray.On), Checked: Tray.On);
        if (Tray.On || Taskbar.Wanted) yield return Line.Rule;
        if (Tray.On) yield return new Line("Choose icons", Run: () => Shell.Open("ms-settings:taskbar"));
        if (Taskbar.Wanted) yield return new Line("Show for 15 s", Run: () => Taskbar.ShowFor(15));
    }

    public static Line[] ForUnknown(TrayIcon i)
    {
        var lines = new List<Line>();
        if (i.IsUpdate) lines.Add(new Line("Windows Update", "Restart", () => Shell.Open("ms-settings:windowsupdate")));
        else lines.AddRange(SearchIndex.Named(i.Label.Split(' ')[0]).Select(a => new Line(a.Name, "Open", () => Shell.Open(a.Target))));
        if (Taskbar.Replaced) { if (lines.Count > 0) lines.Add(Line.Rule); lines.Add(new Line("Show for 15 s", "Taskbar", () => Taskbar.ShowFor(15))); }
        if (lines.Count == 0) lines.Add(new Line(i.Label));
        return lines.ToArray();
    }

    /// <summary>Restarting and shutting down each take one step more, so that a slip of the mouse can't do it.</summary>
    public static Line[] Power() => new[]
    {
        new Line("Lock", "Lock", () => LockWorkStation()),
        new Line("Sleep", "Sleep", () => SetSuspendState(false, false, false)),
        Line.Rule,
        new Line("Restart", "Restart", Sub: new[] { new Line("Restart now", "Restart", () => Process.Start("shutdown.exe", "/r /t 0")) }),
        new Line("Shut down", "Power", Sub: new[] { new Line("Shut down now", "Power", () => Process.Start("shutdown.exe", "/s /t 0")) })
    };

    public static Line[] ForApp(AppItem app, Action pin)
    {
        var lines = new List<Line>();
        lines.AddRange(Windows(app));
        if (app.Running) lines.Add(Line.Rule);
        lines.Add(new Line(app.Running ? "New window" : "Open", app.Running ? "New" : "Open", () => Shell.Open(app.Target)));
        lines.Add(new Line(app.Pinned ? "Unpin" : "Pin", app.Pinned ? "Unpin" : "Pin", pin));
        if (File.Exists(app.Target))
            lines.Add(new Line("More", "More", Sub: new[]
            {
                new Line("Run as admin", "Admin", () => { try { if (Packaged.Is) ByExplorer.Start(app.Target, verb: "runas"); else Process.Start(new ProcessStartInfo(app.Target) { UseShellExecute = true, Verb = "runas" }); } catch { /* declined */ } }),
                new Line("Show in folder", "Folder", () => Shell.Reveal(app.Target))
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

    private static Line Page(string name, string icon, string page) => new(name, icon, () => Shell.Open("ms-settings:" + page));

    public static bool IsOpen => MenuWindow.IsOpen;
    public static void Prepare() => MenuWindow.Prepare(ForBar("Alt+Space", () => { }, () => { }));
    public static void Open(IEnumerable<Line> lines, FrameworkElement at, double gap = 16) => MenuWindow.Open(lines, at, gap);
}
