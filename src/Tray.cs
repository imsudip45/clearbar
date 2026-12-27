using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;

namespace Clearbar;

/// <summary>The icon a program has put into the tray.</summary>
public sealed class TrayIcon : INotifyPropertyChanged
{
    internal string Key = ""; internal IntPtr Window; internal uint Id, Callback, Process; internal Guid Guid; internal int Version; internal bool Hidden, Promoted; internal string Program = "";
    public string Tip { get; internal set; } = "";
    internal bool IsUpdate => Path.GetFileName(Program).Equals("MoNotificationUx.exe", StringComparison.OrdinalIgnoreCase);
    public string Label => Tip.Length > 0 ? Tip.Split('\n')[0].Trim() : IsUpdate ? "Windows Update" : Path.GetFileNameWithoutExtension(Program);
    public ImageSource? Image { get; internal set; }
    public double Size => Image is BitmapSource { PixelWidth: <= 16 } ? 16 : 18;
    public event PropertyChangedEventHandler? PropertyChanged;
    internal void Say() => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(null));
}

/// <summary>
/// Shows the icons of programs in the background. Off unless switched on.
/// Programs send their icons to the window with the class name of the taskbar. While this is on, a hidden window of ours stands
/// before it: it passes every message on to Windows unchanged and gives back Windows' answer, and only then looks at it.
/// So Windows' own tray stays complete, and carries on by itself when clearbar ends, however that happens.
/// Microsoft has not documented these messages. The window has its own thread, so that a busy clearbar holds nobody up.
/// </summary>
internal static class Tray
{
    private delegate IntPtr WndProc(IntPtr h, uint m, IntPtr w, IntPtr l);
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] private struct WNDCLASS { public uint Style; public IntPtr Proc; public int A, B; public IntPtr Instance, Icon, Cursor, Back; public string? Menu; public string Name; }
    [StructLayout(LayoutKind.Sequential)] private struct COPYDATA { public IntPtr Kind; public int Size; public IntPtr Data; }
    [StructLayout(LayoutKind.Sequential)] private struct MSG { public IntPtr H; public uint M; public IntPtr W, L; public uint T; public int X, Y; }
    [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] private static extern ushort RegisterClassW(ref WNDCLASS c);
    [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] private static extern IntPtr CreateWindowExW(uint ex, string cls, string? name, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr p);
    [DllImport("user32")] private static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32")] private static extern bool DestroyWindow(IntPtr h);
    [DllImport("user32")] private static extern void PostQuitMessage(int code);
    [DllImport("user32")] private static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
    [DllImport("user32")] private static extern IntPtr DispatchMessageW(ref MSG m);
    [DllImport("user32")] private static extern IntPtr SetTimer(IntPtr h, IntPtr id, uint ms, IntPtr p);
    [DllImport("user32")] private static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr r);
    [DllImport("user32")] private static extern bool SendNotifyMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32")] private static extern bool ChangeWindowMessageFilterEx(IntPtr h, uint m, uint action, IntPtr s);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern IntPtr FindWindowW(string cls, string? name);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern bool SetPropW(IntPtr h, string name, IntPtr v);
    [DllImport("user32")] private static extern bool GetWindowRect(IntPtr h, out Native.RECT r);
    [DllImport("user32")] private static extern bool IsWindow(IntPtr h);
    [DllImport("user32")] private static extern bool AllowSetForegroundWindow(uint pid);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] private static extern IntPtr GetModuleHandleW(string? n);

    [DllImport("shlwapi")] private static extern IntPtr SHAllocShared(IntPtr data, int size, uint pid);
    [DllImport("shlwapi")] private static extern IntPtr SHLockShared(IntPtr h, uint pid);
    [DllImport("shlwapi")] private static extern bool SHUnlockShared(IntPtr p);
    [DllImport("shlwapi")] private static extern bool SHFreeShared(IntPtr h, uint pid);

    private const uint CopyData = 0x4A, Close = 0x10, Timer = 0x113;
    private static readonly WndProc Proc = OnMessage; // kept, so that it isn't collected
    private static bool _registered;
    private static IntPtr _window, _child;
    private static Thread? _thread;
    private static Dispatcher _ui = Dispatcher.CurrentDispatcher;
    private static readonly List<TrayIcon> All = new();

    public static ObservableCollection<TrayIcon> OnBar { get; } = new();
    public static ObservableCollection<TrayIcon> InPanel { get; } = new();
    public static bool On => _thread != null;
    public static event Action? Changed;
    /// <summary>When we last asked programs for their icons; the bar need not act on that message itself.</summary>
    public static long Asked { get; private set; } = long.MinValue / 2;

    public static void Switch(bool on) { Theme.Set(p => p.TrayIcons = on); if (on) Start(); else { Stop(); if (!Taskbar.Wanted) Taskbar.Guard.Dismiss(); } }

    public static void Start()
    {
        if (_thread != null) return;
        if (!Taskbar.Guard.Ready()) { Log.Write("tray", new InvalidOperationException("no guard, so tray icons stay off")); return; }
        _ui = Application.Current.Dispatcher;
        _thread = new Thread(Run) { IsBackground = true, Name = "tray", Priority = ThreadPriority.AboveNormal };
        _thread.SetApartmentState(ApartmentState.STA);
        _thread.Start();
        Complete();
        Changed?.Invoke();
    }

    public static void Stop()
    {
        if (_thread is not { } t) return;
        _thread = null;
        if (_window != IntPtr.Zero) Native.PostMessage(_window, Close, IntPtr.Zero, IntPtr.Zero);
        t.Join(1500);
        All.Clear(); OnBar.Clear(); InPanel.Clear();
        Changed?.Invoke();
    }

    // ---- the window, on its own thread ----

    private static void Run()
    {
        try
        {
            var inst = GetModuleHandleW(null);
            if (!_registered)
            {
                foreach (var name in new[] { "Shell_TrayWnd", "TrayNotifyWnd" }) { var c = new WNDCLASS { Proc = Marshal.GetFunctionPointerForDelegate(Proc), Instance = inst, Name = name }; RegisterClassW(ref c); }
                _registered = true;
            }
            const uint topmost = 0x8, tool = 0x80, noActivate = 0x08000000, popup = 0x80000000, child = 0x40000000;
            _window = CreateWindowExW(topmost | tool | noActivate, "Shell_TrayWnd", "", popup, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, inst, IntPtr.Zero);
            if (_window == IntPtr.Zero) throw new Win32Exception();
            SetPropW(_window, Taskbar.Mark, new IntPtr(1));
            _child = CreateWindowExW(0, "TrayNotifyWnd", "", child, 0, 0, 0, 0, _window, IntPtr.Zero, inst, IntPtr.Zero); // some programs look for it
            ChangeWindowMessageFilterEx(_window, CopyData, 1, IntPtr.Zero); // programs with fewer rights have icons too
            Lead();
            SetTimer(_window, new IntPtr(1), 300, IntPtr.Zero);
            Asked = Environment.TickCount64;
            SendNotifyMessageW(new IntPtr(0xFFFF), Native.RegisterWindowMessage("TaskbarCreated"), IntPtr.Zero, IntPtr.Zero); // asks every program to send its icon again
            while (GetMessageW(out var m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
        }
        catch (Exception e) { Log.Write("tray", e); }
        _window = IntPtr.Zero;
    }

    /// <summary>Programs find the frontmost window of this class, so ours has to be before the real one, and in the same place.</summary>
    private static void Lead()
    {
        var real = Taskbar.Window;
        GetWindowRect(real, out var r); GetWindowRect(_window, out var now);
        if (FindWindowW("Shell_TrayWnd", null) == _window && (real == IntPtr.Zero || (now.Left, now.Top, now.Right, now.Bottom) == (r.Left, r.Top, r.Right, r.Bottom))) return;
        Native.SetWindowPos(_window, new IntPtr(-1), r.Left, r.Top, r.Width, r.Height, 0x10);
        Native.SetWindowPos(_child, IntPtr.Zero, Math.Max(0, r.Width - 300), 0, 300, r.Height, 0x14);
    }

    private static IntPtr OnMessage(IntPtr h, uint m, IntPtr w, IntPtr l)
    {
        try
        {
            if (h != _window) return DefWindowProcW(h, m, w, l);
            if (m == Timer) { Lead(); return IntPtr.Zero; }
            if (m == Close) { DestroyWindow(h); PostQuitMessage(0); return IntPtr.Zero; }
            if (m == CopyData && l != IntPtr.Zero) return OnData(w, l);
            if (m is 0x111 or 0x112 || m is >= 0x400 and < 0xC000) return PassOn(m, w, l);
        }
        catch (Exception e) { Log.Write("tray message", e); }
        return DefWindowProcW(h, m, w, l);
    }

    private static IntPtr PassOn(uint m, IntPtr w, IntPtr l)
    {
        var real = Taskbar.Window;
        return real != IntPtr.Zero && SendMessageTimeoutW(real, m, w, l, 2, 3000, out var r) != IntPtr.Zero ? r : IntPtr.Zero;
    }

    private static unsafe IntPtr OnData(IntPtr w, IntPtr l)
    {
        var d = *(COPYDATA*)l; var p = (byte*)d.Data; int n = d.Size;
        if (d.Kind == 3 && n >= 40 && Where(p) is { } spot) return spot;
        if (d.Kind == 0 && p != null && n >= 60 && Native.GetWindowThreadProcessId(w, out var from) != 0 && from == Environment.ProcessId) return OwnSpace(d, w);
        var answer = PassOn(CopyData, w, l);
        if (d.Kind != 1 || p == null || n < 8 + 24 || *(uint*)p != 0x34753423) return answer;
        int what = *(int*)(p + 4);
        if (what == 0 && answer == IntPtr.Zero)
        {
            // Windows has this icon already, as we asked for all of them again. It takes the news as a change instead.
            var copy = new byte[n]; Marshal.Copy(d.Data, copy, 0, n);
            fixed (byte* q = copy) { *(int*)(q + 4) = 1; var again = new COPYDATA { Kind = d.Kind, Size = n, Data = (IntPtr)q }; answer = PassOn(CopyData, w, (IntPtr)(&again)); }
        }
        Read(p + 8, n - 8, what, answer != IntPtr.Zero);
        return answer;
    }

    /// <summary>
    /// The bar's own wish for space at the edge of the screen. It comes with memory that Windows shares with the receiver; as
    /// that is ourselves here, it is a plain address that Explorer can't read. So it gets shared once more, with Explorer.
    /// </summary>
    private static unsafe IntPtr OwnSpace(COPYDATA d, IntPtr w)
    {
        const int size = 40, shared = 48, owner = 56;
        if (Native.GetWindowThreadProcessId(Taskbar.Window, out var explorer) == 0) return IntPtr.Zero;
        var copy = new byte[d.Size]; Marshal.Copy(d.Data, copy, 0, d.Size);
        fixed (byte* q = copy)
        {
            var again = new COPYDATA { Kind = d.Kind, Size = d.Size, Data = (IntPtr)q };
            var mine = *(IntPtr*)(q + shared) == IntPtr.Zero ? IntPtr.Zero : SHLockShared(*(IntPtr*)(q + shared), *(uint*)(q + owner));
            if (mine == IntPtr.Zero) return PassOn(CopyData, w, (IntPtr)(&again));
            var theirs = SHAllocShared(mine, size, explorer);
            try
            {
                if (theirs == IntPtr.Zero) return IntPtr.Zero;
                *(IntPtr*)(q + shared) = theirs; *(uint*)(q + owner) = explorer;
                var answer = PassOn(CopyData, w, (IntPtr)(&again));
                var back = SHLockShared(theirs, explorer);
                if (back != IntPtr.Zero) { Buffer.MemoryCopy((void*)back, (void*)mine, size, size); SHUnlockShared(back); }
                return answer;
            }
            finally { if (theirs != IntPtr.Zero) SHFreeShared(theirs, explorer); SHUnlockShared(mine); }
        }
    }

    /// <summary>Windows does not tell the path of protected programs, such as NVIDIA's. Their name it does tell.</summary>
    private static string FileOf(uint pid)
    {
        if (Native.Program(pid).Path is { Length: > 0 } path) return path;
        try { using var p = System.Diagnostics.Process.GetProcessById((int)pid); return p.ProcessName + ".exe"; } catch { return ""; }
    }

    public static bool IsWindowsOwn(Guid guid) => guid.ToString().StartsWith("7820ae7", StringComparison.Ordinal);

    /// <summary>What a program says about its icon. The layout is that of 32-bit programs, whatever the program is.</summary>
    private static unsafe void Read(byte* p, int n, int what, bool accepted)
    {
        uint U(int at) => at + 4 <= n ? *(uint*)(p + at) : 0;
        uint window = U(4), id = U(8), flags = U(12);
        var guid = (flags & 0x20) != 0 && n >= 952 ? *(Guid*)(p + 936) : Guid.Empty;
        if (IsWindowsOwn(guid)) return; // network, sound and battery of Windows; the bar shows these itself
        var key = guid != Guid.Empty ? guid.ToString() : $"{window}/{id}";
        if (what == 2) { _ui.BeginInvoke(() => { if (All.RemoveAll(i => i.Key == key) > 0) Arrange(); }); return; }
        if (what == 4) { int version = (int)U(800); _ui.BeginInvoke(() => { if (All.Find(i => i.Key == key) is { } i) { i.Version = version; TrayFinder.Learn(i); } }); return; }
        if (what is not (0 or 1) || (!accepted && what == 1)) return;

        var h = new IntPtr((int)window);
        uint callback = U(16); string tip = (flags & 4) != 0 && n >= 280 ? new string((char*)(p + 24), 0, 128) : "";
        int end = tip.IndexOf('\0'); if (end >= 0) tip = tip[..end];
        bool stated = (flags & 8) != 0 && (U(284) & 1) != 0, hidden = (U(280) & 1) != 0;
        BitmapSource? image = null;
        if ((flags & 2) != 0 && U(20) != 0)
            try { image = Lighten(Imaging.CreateBitmapSourceFromHIcon(new IntPtr((int)U(20)), Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions())); image.Freeze(); } catch { /* the program has already thrown it away */ }
        Native.GetWindowThreadProcessId(h, out var pid);
        _ui.BeginInvoke(() =>
        {
            if (!On) return;
            var i = All.Find(x => x.Key == key);
            if (i == null && h == IntPtr.Zero) return; // a change to an icon we were never told about
            if (i == null) All.Add(i = new TrayIcon { Key = key, Guid = guid, Program = FileOf(pid) });
            else if (what == 0) i.Version = 0;
            if (h != IntPtr.Zero) (i.Window, i.Id, i.Process) = (h, id, pid); // with an id of its own, an icon can be changed without naming the window
            if ((flags & 1) != 0) i.Callback = callback;
            if ((flags & 4) != 0) i.Tip = tip;
            if (stated) i.Hidden = hidden;
            if (image != null) i.Image = image;
            TrayFinder.Learn(i); i.Say(); Arrange();
        });
    }

    /// <summary>Adds the icons nobody sent us. A little later than the rest, as programs need a moment to answer.</summary>
    private static async void Complete()
    {
        foreach (var wait in new[] { 2500, 9000 })
        {
            await Task.Delay(wait);
            if (!On) return;
            var have = All.Select(i => (File: Path.GetFileName(i.Program), i.Id, i.Guid)).ToList();
            var found = await Task.Run(() => TrayFinder.Seek((file, id, guid) => have.Any(h => h.File.Equals(file, StringComparison.OrdinalIgnoreCase) && (guid != Guid.Empty ? h.Guid == guid : h.Id == id))));
            if (!On) return;
            foreach (var f in found)
            {
                var key = f.Guid != Guid.Empty ? f.Guid.ToString() : $"{(uint)f.Window.ToInt64()}/{f.Id}";
                if (All.Any(i => i.Key == key)) continue;
                var icon = new TrayIcon { Key = key, Window = f.Window, Process = f.Process, Id = f.Id, Guid = f.Guid, Program = f.Program, Tip = f.Tip, Image = f.Image };
                TrayFinder.Recall(icon); All.Add(icon);
            }
            if (found.Count > 0) Arrange();
        }
    }

    /// <summary>Some programs send a black drawing, meant for a light taskbar. On dark glass it has to be white.</summary>
    public static BitmapSource Lighten(BitmapSource image)
    {
        var b = new FormatConvertedBitmap(image, PixelFormats.Bgra32, null, 0);
        int w = b.PixelWidth, h = b.PixelHeight; var px = new byte[w * h * 4]; b.CopyPixels(px, w * 4, 0);
        long solid = 0, dark = 0;
        for (int i = 0; i < px.Length; i += 4) if (px[i + 3] > 100) { solid++; if (Math.Max(px[i], Math.Max(px[i + 1], px[i + 2])) < 70) dark++; }
        if (solid == 0 || dark < solid * 0.95) return image;
        for (int i = 0; i < px.Length; i += 4) for (int c = 0; c < 3; c++) px[i + c] = (byte)(255 - px[i + c]);
        return BitmapSource.Create(w, h, 96, 96, PixelFormats.Bgra32, null, px, w * 4);
    }

    // ---- which icons, and where ----

    /// <summary>Icons whose program is gone, and the choice in Windows' settings, which may have changed. Called now and then.</summary>
    public static void Refresh() { if (On) { Taskbar.Guard.Ready(); All.RemoveAll(i => !IsWindow(i.Window)); Arrange(); } }

    private static void Arrange()
    {
        var choices = Choices();
        foreach (var i in All)
        {
            var own = choices.Where(c => c.File.Equals(Path.GetFileName(i.Program), StringComparison.OrdinalIgnoreCase)).ToList();
            i.Promoted = Theme.Now.TrayShown.TryGetValue(TrayFinder.Name(i), out var mine) ? mine : own.Count > 0 && (own.Find(c => c.Id == i.Id) is { File: not null } same ? same.Shown : own.Any(c => c.Shown));
        }
        var seen = All.Where(i => !i.Hidden && i.Image != null).ToList();
        var bar = seen.Where(i => i.Promoted).Take(6).ToList();
        Fill(OnBar, bar); Fill(InPanel, seen.Except(bar).ToList());

        // One at a time: the rest stay as they are, on the screen and for screen readers.
        static void Fill(ObservableCollection<TrayIcon> list, List<TrayIcon> want)
        {
            for (int i = list.Count - 1; i >= 0; i--) if (!want.Contains(list[i])) list.RemoveAt(i);
            for (int i = 0; i < want.Count; i++) { int at = list.IndexOf(want[i]); if (at < 0) list.Insert(i, want[i]); else if (at != i) list.Move(at, i); }
        }
    }

    /// <summary>Puts an icon on the bar, or into the panel behind the arrow.</summary>
    public static void Promote(TrayIcon i, bool on) { Theme.Set(p => p.TrayShown[TrayFinder.Name(i)] = on); Arrange(); }

    /// <summary>Which icons Windows' own settings show beside the clock (Taskbar, Other system tray icons). Only read.</summary>
    private static List<(string File, uint Id, bool Shown)> Choices()
    {
        var list = new List<(string, uint, bool)>();
        try
        {
            using var all = Registry.CurrentUser.OpenSubKey(@"Control Panel\NotifyIconSettings");
            foreach (var n in all?.GetSubKeyNames() ?? Array.Empty<string>())
                using (var k = all!.OpenSubKey(n))
                    if (k?.GetValue("ExecutablePath") is string path) list.Add((Path.GetFileName(path), k.GetValue("UID") is int id ? (uint)id : uint.MaxValue, k.GetValue("IsPromoted") is 1));
        }
        catch { /* then all go into the panel */ }
        return list;
    }

    // ---- clicks ----

    private sealed record Spot(uint Window, uint Id, Guid Guid, Native.RECT Rect, long Time);
    private static volatile Spot? _spot;

    /// <summary>Remembers where an icon is, for programs that ask, to open their window beside it.</summary>
    public static void At(TrayIcon i, Rect px) => _spot = new Spot((uint)i.Window.ToInt64(), i.Id, i.Guid, new Native.RECT { Left = (int)px.Left, Top = (int)px.Top, Right = (int)px.Right, Bottom = (int)px.Bottom }, Environment.TickCount64);

    private static unsafe IntPtr? Where(byte* p)
    {
        if (_spot is not { } s || (!Taskbar.Replaced && Environment.TickCount64 - s.Time > 3000)) return null;
        var guid = *(Guid*)(p + 24);
        if (guid != Guid.Empty ? guid != s.Guid : (*(uint*)(p + 16), *(uint*)(p + 20)) != (s.Window, s.Id)) return null;
        return *(int*)(p + 4) switch { 1 => Pair(s.Rect.Left, s.Rect.Top), 2 => Pair(s.Rect.Width, s.Rect.Height), _ => null };
    }

    private static IntPtr Pair(int low, int high) => new((high << 16) | (low & 0xFFFF));

    public static void Send(TrayIcon i, params uint[] messages)
    {
        if (!IsWindow(i.Window)) { Refresh(); return; }
        if (i.Callback == 0) return;
        AllowSetForegroundWindow(i.Process); // so that its menu or window can come to the front
        Native.GetCursorPos(out var c);
        foreach (var m in messages)
            if (i.Version >= 4) Native.PostMessage(i.Window, i.Callback, Pair(c.X, c.Y), Pair((int)m, (int)i.Id));
            else Native.PostMessage(i.Window, i.Callback, new IntPtr((int)i.Id), new IntPtr((int)m));
    }

    // From version 3 on, programs also get the meaning of the click: chosen (0x400), menu wanted (0x7B).
    public static void Left(TrayIcon i, bool twice) { if (twice) Send(i, 0x203, 0x202); else if (i.Version >= 3) Send(i, 0x201, 0x202, 0x400); else Send(i, 0x201, 0x202); }
    public static void Right(TrayIcon i) { if (i.Version >= 3) Send(i, 0x204, 0x205, 0x7B); else Send(i, 0x204, 0x205); }
    public static void Middle(TrayIcon i) => Send(i, 0x207, 0x208);
}

/// <summary>One tray icon on the bar or in the panel.</summary>
public sealed class TrayButton : Button
{
    [DllImport("user32")] internal static extern uint GetDoubleClickTime();
    private static TrayIcon? _last; private static long _when;
    /// <summary>Whether the latest click on any icon was the second of a double click.</summary>
    internal static bool Twice { get; private set; }
    private TrayIcon? Icon => DataContext as TrayIcon;
    public TrayButton() => Focusable = false;

    private void Mark() { if (Icon is { } i && PresentationSource.FromVisual(this) != null) Tray.At(i, new Rect(PointToScreen(default), PointToScreen(new Point(ActualWidth, ActualHeight)))); }
    protected override void OnMouseEnter(MouseEventArgs e) { base.OnMouseEnter(e); Mark(); if (Icon is { } i) Tray.Send(i, 0x200); }
    protected override void OnPreviewMouseLeftButtonDown(MouseButtonEventArgs e) { Mark(); base.OnPreviewMouseLeftButtonDown(e); }
    /// <summary>Counted here, as WPF starts counting anew when the program's window comes to the front between the two clicks.</summary>
    protected override void OnClick()
    {
        long now = Environment.TickCount64;
        Twice = Icon != null && Icon == _last && now - _when <= GetDoubleClickTime();
        (_last, _when) = (Twice ? null : Icon, now);
        Mark();
        Stays = Icon is { Callback: 0 } unknown && Offer(unknown, true);
        if (!Stays && Icon is { } i) Tray.Left(i, Twice);
        base.OnClick();
    }
    protected override void OnPreviewMouseRightButtonUp(MouseButtonEventArgs e) { e.Handled = true; Mark(); if (Icon is { } i && !(i.Callback == 0 && Offer(i, false))) Tray.Right(i); }

    /// <summary>Whether a menu of ours has opened, so that the panel below it should stay.</summary>
    internal static bool Stays { get; private set; }

    /// <summary>Until we have heard how a program wants its clicks, we offer what its icon stands for. True when a menu opened.</summary>
    private bool Offer(TrayIcon i, bool left)
    {
        var lines = Menus.ForUnknown(i);
        if (left && i.IsUpdate) { lines[0].Run!(); return false; }
        Menus.Open(lines, this); return true;
    }
    protected override void OnPreviewMouseUp(MouseButtonEventArgs e) { base.OnPreviewMouseUp(e); if (e.ChangedButton == MouseButton.Middle && Icon is { } i) { Mark(); Tray.Middle(i); } }
}
