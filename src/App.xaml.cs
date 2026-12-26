using System.Windows;

namespace Clearbar;

public partial class App : Application
{
    private EventWaitHandle? _quit;
    private BarWindow? _bar;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        _quit = new EventWaitHandle(false, EventResetMode.AutoReset, "Local\\clearbar-quit", out var first);
        if (e.Args.Contains("--quit")) { if (!first) _quit.Set(); Shutdown(); return; }
        if (!first) { Shutdown(); return; } // one is already running
        DispatcherUnhandledException += (_, x) => { Log.Write("unexpected", x.Exception); x.Handled = true; };
        ThreadPool.RegisterWaitForSingleObject(_quit, (_, _) => Dispatcher.BeginInvoke(Quit), null, -1, true);
        SessionEnding += (_, _) => Quit();
        Glass.Choose(e.Args.Contains("--light"));
        Theme.Load();
        Glass.Refresh();
        _bar = new BarWindow();
        _bar.Show();
        SearchIndex.LoadApps();
        FileIndex.Refresh();
    }

    public void Quit() { _bar?.Close(); Shutdown(); }
}

internal static class Log
{
    private static readonly object Gate = new();
    public static void Write(string where, Exception e)
    {
        try { lock (Gate) File.AppendAllText(Path.Combine(AppContext.BaseDirectory, "clearbar.log"), $"{DateTime.Now:s} {where}: {e}\n"); } catch { }
    }
}
