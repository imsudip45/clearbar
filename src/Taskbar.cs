using System.Diagnostics;
using System.Runtime.InteropServices;

namespace Clearbar;

/// <summary>
/// Hides the Windows taskbar on the main screen while clearbar stands in for it.
/// Only its window is hidden: no setting of Windows is changed, so there is nothing to undo but showing it again.
/// Other screens keep their taskbar, since clearbar is on the main screen only.
/// </summary>
internal static class Taskbar
{
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string? name);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern IntPtr GetPropW(IntPtr h, string name);
    [DllImport("user32")] private static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr r);
    /// <summary>Asks the bar for a sign of life. Windows itself only notices a hang once something wants to use the window.</summary>
    private static bool Answers(IntPtr bar) => SendMessageTimeoutW(bar, 0, IntPtr.Zero, IntPtr.Zero, 0, 700, out _) != IntPtr.Zero;

    private static DateTime _shownUntil = DateTime.MinValue;
    private static bool _hidden;

    /// <summary>The bar's own window, so that the guard can tell whether it still answers.</summary>
    public static IntPtr Bar { get; set; }
    public static bool Wanted => Theme.Now.ReplaceTaskbar;
    /// <summary>Whether clearbar has the taskbar's place right now.</summary>
    public static bool Replaced => _hidden;
    public static event Action? Changed;

    /// <summary>What our own stand-in for the taskbar is marked with (see Tray), so that nobody here takes it for the real one.</summary>
    public const string Mark = "clearbar";
    public static IntPtr Window
    {
        get
        {
            var w = IntPtr.Zero;
            do w = FindWindowExW(IntPtr.Zero, w, "Shell_TrayWnd", null); while (w != IntPtr.Zero && GetPropW(w, Mark) != IntPtr.Zero);
            return w;
        }
    }

    private static IntPtr StandIn(int pid)
    {
        var w = IntPtr.Zero;
        do w = FindWindowExW(IntPtr.Zero, w, "Shell_TrayWnd", null); while (w != IntPtr.Zero && (GetPropW(w, Mark) == IntPtr.Zero || Native.GetWindowThreadProcessId(w, out var p) == 0 || p != pid));
        return w;
    }

    public static void Switch(bool on)
    {
        Theme.Set(p => p.ReplaceTaskbar = on);
        _shownUntil = DateTime.MinValue;
        Keep();
        if (!on && !Tray.On) Guard.Dismiss();
    }

    /// <summary>For the things only the taskbar has, such as the icons of programs in the background.</summary>
    public static void ShowFor(int seconds) { _shownUntil = DateTime.UtcNow.AddSeconds(seconds); Keep(); }

    /// <summary>Makes the screen agree with the switch. Called now and then, as Windows sometimes shows the taskbar by itself.</summary>
    public static void Keep()
    {
        bool hide = Wanted && DateTime.UtcNow >= _shownUntil;
        if (hide && !Guard.Ready()) hide = false; // nobody to bring it back: leave it alone
        var w = Window;
        if (w != IntPtr.Zero)
        {
            if (hide && Native.IsWindowVisible(w)) Native.ShowWindowAsync(w, 0);
            else if (!hide && _hidden) Show();
        }
        if (hide != _hidden) { _hidden = hide; Changed?.Invoke(); }
    }

    public static void Show() { var w = Window; if (w != IntPtr.Zero && !Native.IsWindowVisible(w)) Native.ShowWindowAsync(w, 8); }

    /// <summary>When clearbar ends in the ordinary way.</summary>
    public static void Release() { if (_hidden) { _hidden = false; Show(); } Guard.Dismiss(); }

    /// <summary>
    /// A second, small process that waits for clearbar to end, however that happens, and shows the taskbar.
    /// It also does so when clearbar stops answering. If the receiver of tray icons stops answering, it ends clearbar:
    /// programs wait without limit for an answer about their icon, and are free again the moment the receiver is gone.
    /// </summary>
    internal static class Guard
    {
        private static DateTime _asked = DateTime.MinValue;
        private static string Name(int pid) => $"Local\\clearbar-guard-{pid}";

        private static bool Alive()
        {
            if (!EventWaitHandle.TryOpenExisting(Name(Environment.ProcessId), out var e)) return false;
            e.Dispose(); return true;
        }

        /// <summary>True once a guard is on duty. Starts one if there is none.</summary>
        public static bool Ready()
        {
            if (Alive()) return true;
            if (DateTime.UtcNow - _asked < TimeSpan.FromSeconds(5)) return false;
            _asked = DateTime.UtcNow;
            try
            {
                // By way of a process that ends at once: the guard is then not our child, and ending our process tree spares it.
                using var p = Process.Start(new ProcessStartInfo(Environment.ProcessPath!, $"--start-guard {Environment.ProcessId} {Bar}") { UseShellExecute = false, CreateNoWindow = true });
                for (int i = 0; i < 60; i++) { if (Alive()) return true; Thread.Sleep(50); }
            }
            catch (Exception e) { Log.Write("guard", e); }
            return false;
        }

        public static void Dismiss() { if (EventWaitHandle.TryOpenExisting(Name(Environment.ProcessId), out var e)) { e.Set(); e.Dispose(); } }

        public static void Launch(string pid, string bar) => Process.Start(new ProcessStartInfo(Environment.ProcessPath!, $"--guard {pid} {bar}") { UseShellExecute = false, CreateNoWindow = true });

        public static void Run(int pid, IntPtr bar)
        {
            using var dismissed = new EventWaitHandle(false, EventResetMode.ManualReset, Name(pid), out var first);
            if (!first) return;
            Process watched;
            try { watched = Process.GetProcessById(pid); } catch { Show(); return; }
            int silent = 0, deaf = 0;
            while (!watched.WaitForExit(1000))
            {
                if (dismissed.WaitOne(0)) { Show(); return; }
                silent = bar != IntPtr.Zero && !Answers(bar) ? silent + 1 : 0;
                if (silent >= 3) Show();
                var tray = StandIn(pid);
                deaf = tray != IntPtr.Zero && !Answers(tray) ? deaf + 1 : 0;
                if (deaf >= 3) try { Log.Write("guard", new TimeoutException("clearbar did not answer about tray icons and was ended")); watched.Kill(); } catch { /* it has just ended */ }
            }
            Show();
        }
    }
}

internal static class Program
{
    [STAThread]
    public static void Main(string[] args)
    {
        switch (args.FirstOrDefault())
        {
            case "--start-guard": Taskbar.Guard.Launch(args[1], args[2]); return;
            case "--guard": Taskbar.Guard.Run(int.Parse(args[1]), new IntPtr(long.Parse(args[2]))); return;
            case "--restore": Taskbar.Show(); return;
        }
        var app = new App();
        app.InitializeComponent();
        app.Run();
    }
}
