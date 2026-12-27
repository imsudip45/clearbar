using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>
/// Brings whole windows in and out. The window is drawn once; Windows then fades and moves the finished picture,
/// one step for each picture the screen shows. WPF's animation clock runs unevenly and draws everything again each time.
/// </summary>
internal sealed class Stage
{
    [DllImport("dwmapi")] private static extern int DwmFlush();
    [DllImport("user32")] private static extern bool SetLayeredWindowAttributes(IntPtr h, uint key, byte alpha, uint flags);

    private static readonly List<Stage> Playing = new();
    private static readonly AutoResetEvent Wake = new(false);
    private static Thread? _pace;

    private readonly Window _window; private readonly GlassPanel _glass; private readonly IntPtr _handle;
    private double _level, _dx, _dy;                 // what shows now
    private double _level0, _dx0, _dy0, _level1, _dx1, _dy1; // where this motion starts and ends
    private double _ms; private long _began; private bool _playing; private Action? _done;

    /// <summary>For a window made by <see cref="Direct"/>, once it has a handle.</summary>
    public Stage(Window window, GlassPanel glass)
    {
        (_window, _glass) = (window, glass);
        _handle = new WindowInteropHelper(window).Handle;
        // WPF takes this style away again from its ordinary windows, by changing the message that announces it. So it is announced to nobody.
        const int layered = 0x80000, changing = 0x7C;
        HwndSource.FromHwnd(_handle)!.AddHook((IntPtr _, int msg, IntPtr w, IntPtr l, ref bool handled) => { if (msg == changing && w.ToInt64() == -20) { Marshal.WriteInt32(l, 4, Marshal.ReadInt32(l, 4) | layered); handled = true; } return IntPtr.Zero; });
        Native.SetWindowLong(_handle, -20, new IntPtr(Native.GetWindowLong(_handle, -20).ToInt64() | layered));
        Fades = (Native.GetWindowLong(_handle, -20).ToInt64() & layered) != 0;
        Show(0);
    }

    /// <summary>Home position in pixels, wherever the window is at the moment.</summary>
    public void At(double x, double y) { (_x, _y) = ((int)Math.Round(x), (int)Math.Round(y)); _placed = true; }
    private int _x, _y; private bool _placed;

    /// <summary>Call when the window is visible and laid out. <paramref name="dx"/> and <paramref name="dy"/>: how far away it starts, in pixels.</summary>
    public void In(double dx, double dy, bool resume)
    {
        if (!Motion.On) { _dx = _dy = 0; Show(1); _playing = false; return; }
        if (!resume) { (_level, _dx, _dy) = (0, dx, dy); Show(0); }
        Play(1, 0, 230 * Theme.Time, null);
    }

    public void Out(double dy, Action gone)
    {
        if (!Motion.On) { Show(0); gone(); return; }
        Play(0, dy, 150 * Theme.Time, gone);
    }

    /// <summary>For what leaves by itself, while nobody asked for it: sets off slowly and glides away.</summary>
    public void Glide(double dx, double dy, double ms, Action gone)
    {
        if (!Motion.On) { Show(0); gone(); return; }
        Play(0, dy, ms * Theme.Time, gone, dx, true);
    }

    /// <summary>To another home, from wherever it is now.</summary>
    public void Move(double x, double y, bool soft = false)
    {
        int oldX = _x, oldY = _y; At(x, y);
        if (oldX == _x && oldY == _y) return;
        if (!Motion.On) { Show(1); return; }
        (_dx, _dy) = (_dx + oldX - _x, _dy + oldY - _y); Play(1, 0, (soft ? 300 : 230) * Theme.Time, null, 0, soft);
    }

    /// <summary>Out of sight at once, while something else is put in.</summary>
    public void Blank() { _playing = false; _done = null; Show(0); }

    private bool _soft;
    private void Play(double level, double dy, double ms, Action? done, double dx = 0, bool soft = false)
    {
        (_dx1, _soft) = (dx, soft);
        (_level0, _dx0, _dy0, _level1, _dy1, _ms, _done, _began, _playing) = (_level, _dx, _dy, level, dy, ms, done, 0, true);
        if (!Playing.Contains(this)) Playing.Add(this);
        if (_pace == null) { _pace = new Thread(() => Pace(_window.Dispatcher)) { IsBackground = true, Priority = ThreadPriority.Highest, Name = "motion" }; _pace.Start(); }
        Wake.Set();
    }

    private static volatile bool _any;
    private static void Pace(Dispatcher ui)
    {
        while (Wake.WaitOne())
            do
            {
                DwmFlush(); // returns when the screen has taken a picture
                try { ui.Invoke(StepAll, DispatcherPriority.Send); } catch { return; } // closing down
            } while (_any);
    }

    private static void StepAll()
    {
        foreach (var s in Playing.ToArray()) s.Step();
        Playing.RemoveAll(s => !s._playing);
        _any = Playing.Count > 0;
    }

    private void Step()
    {
        if (!_playing) return;
        if (_began == 0) _began = Stopwatch.GetTimestamp();
        double p = Math.Min(1, Stopwatch.GetElapsedTime(_began).TotalMilliseconds / _ms);
        double move = 1 - Math.Pow(1 - p, 3), fade = _level1 > 0 ? Math.Min(1, 1 - Math.Pow(1 - Math.Min(1, p / 0.75), 2)) : Math.Sin(p * Math.PI / 2);
        if (_soft) move = fade = p * p * (3 - 2 * p);
        _dx = _dx0 + (_dx1 - _dx0) * move; _dy = _dy0 + (_dy1 - _dy0) * move;
        Show(_level0 + (_level1 - _level0) * fade);
        if (p < 1) return;
        _playing = false;
        var done = _done; _done = null; done?.Invoke();
    }

    internal bool Fades { get; }

    private void Show(double level)
    {
        _level = level;
        SetLayeredWindowAttributes(_handle, 0, (byte)Math.Round(level * 255), 2);
        if (_placed && _window.IsVisible) Native.SetWindowPos(_handle, IntPtr.Zero, _x + (int)Math.Round(_dx), _y + (int)Math.Round(_dy), 0, 0, 0x415); // place only
        _glass.Level = level; // the glass follows its window by itself
    }
}
