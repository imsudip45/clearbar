using System.Windows;

namespace Clearbar;

public partial class App : Application
{
    private EventWaitHandle? _quit;
    private BarWindow? _bar;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        int pictures = Array.IndexOf(e.Args, "--pictures");
        if (pictures >= 0 && pictures + 1 < e.Args.Length) { DrawPictures(e.Args[pictures + 1]); return; }
        bool setup = Installer.IsSetup(e.Args), remove = e.Args.Contains("--uninstall");
        if (setup || remove) { ShowInstaller(remove, e.Args.Contains("--quiet")); return; }
        _quit = new EventWaitHandle(false, EventResetMode.AutoReset, "Local\\clearbar-quit", out var alone);
        if (e.Args.Contains("--quit")) { if (!alone) _quit.Set(); Shutdown(); return; }
        if (!alone) { Shutdown(); return; } // one is already running
        DispatcherUnhandledException += (_, x) => { Log.Write("unexpected", x.Exception); x.Handled = true; };
        ThreadPool.RegisterWaitForSingleObject(_quit, (_, _) => Dispatcher.BeginInvoke(Quit), null, -1, true);
        SessionEnding += (_, _) => Quit();
        Glass.Choose(e.Args.Contains("--light"));
        Packs.Load();
        bool first = e.Args.Contains("--first") || (Packaged.Is && !Theme.Known);
        Theme.Load();
        if (first) Theme.Set(p => { p.ReplaceTaskbar = true; p.TrayIcons = true; });
        int skip = Array.IndexOf(e.Args, "--skip"); if (skip >= 0 && skip + 1 < e.Args.Length) Theme.Set(p => p.SkipVersion = e.Args[skip + 1]);
        Glass.Refresh();
        NightLight.Apply();
        _bar = new BarWindow();
        _bar.Show();
        if (first) { Clearbar.Startup.Switch(true); Dispatcher.InvokeAsync(async () => { await Task.Delay(1500); _bar?.Welcome(); }); }
        Installer.Settle(e.Args.Contains("--updated"));
        SearchIndex.LoadApps();
        FileIndex.Refresh();
    }

    private async void DrawPictures(string folder)
    {
        try { Packs.Load(); Glass.Choose(true); Theme.Load(); await Pictures.Draw(folder); } catch (Exception x) { File.WriteAllText(Path.Combine(folder, "error.txt"), x.ToString()); }
        Shutdown();
    }

    private void ShowInstaller(bool remove, bool quiet)
    {
        int code = 0;
        try
        {
            Packs.Load(); Theme.Load(); Glass.Choose(false); Glass.Refresh();
            if (!quiet) Installer.Ask(remove); else if (remove) Installer.Remove(Environment.GetCommandLineArgs().Contains("--all")); else Installer.Install();
        }
        catch (Exception x) { Log.Write("setup", x); code = 1; }
        Shutdown(code);
    }

    public void Quit() { _bar?.Close(); Shutdown(); }
}

internal static class Log
{
    private static readonly object Gate = new();
    public static void Write(string where, Exception e)
    {
        try { lock (Gate) File.AppendAllText(Path.Combine(Packaged.Folder, "clearbar.log"), $"{DateTime.Now:s} {where}: {e}\n"); } catch { }
    }
}
