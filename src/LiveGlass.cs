using System.Runtime.InteropServices;

namespace Clearbar;

/// <summary>
/// Real glass: a borderless window right below ours that shows a live blur of whatever lies behind it, with round corners.
/// The blur is made by the Windows compositor (Windows.UI.Composition), so it costs the processor nothing.
/// .NET has no built-in types for it; the calls go through the interface tables, whose order comes from Windows.UI.winmd.
/// </summary>
internal sealed unsafe class LiveGlass : IDisposable
{
    [StructLayout(LayoutKind.Sequential)] private struct V2 { public float X, Y; }
    [StructLayout(LayoutKind.Sequential)] private struct QueueOptions { public int Size, Thread, Apartment; }

    [DllImport("CoreMessaging", PreserveSig = false)] private static extern void CreateDispatcherQueueController(QueueOptions o, out IntPtr controller);
    [DllImport("combase", PreserveSig = false)] private static extern void RoActivateInstance(IntPtr name, out IntPtr instance);
    [DllImport("combase", CharSet = CharSet.Unicode, PreserveSig = false)] private static extern void WindowsCreateString(string s, int n, out IntPtr h);
    [DllImport("combase")] private static extern int WindowsDeleteString(IntPtr h);
    [DllImport("dwmapi")] private static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n);
    [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] private static extern IntPtr CreateWindowExW(uint ex, string cls, string name, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr p);
    [DllImport("user32")] private static extern bool DestroyWindow(IntPtr h);

    private static readonly Guid ICompositor = new("B403CA50-7F8C-4E83-985F-CC45060036D8");
    private static readonly Guid ICompositor3 = new(3386740464, 28337, 20028, 166, 88, 103, 93, 156, 100, 212, 171);
    private static readonly Guid ICompositor7 = new(3544727469, 39442, 21434, 191, 200, 136, 183, 255, 121, 119, 198);
    private static readonly Guid IDesktopInterop = new("29E691FA-4567-4DCA-B319-D0F207EB6807");
    private static readonly Guid ITarget = new(2713626810, 55078, 18019, 129, 41, 107, 94, 121, 39, 255, 166);
    private static readonly Guid IVisual = new(293478445, 43097, 19593, 135, 59, 194, 170, 86, 103, 136, 227);
    private static readonly Guid IBrush = new("AB0D7608-30C0-40E9-B568-B60A6BD1FB46");
    private static readonly Guid IClip = new(483207762, 53191, 19150, 153, 131, 20, 107, 184, 235, 106, 60);

    private static IntPtr _compositor, _compositor3, _compositor7, _interop;
    private static bool _tried;

    private IntPtr _window, _target, _sprite, _visual;
    private int _x, _y, _w, _h; private float _radius = -1, _opacity = -1; private bool _shown;

    private static void* Slot(IntPtr o, int n) => (*(void***)o)[n];
    private static IntPtr As(IntPtr o, Guid iid) { Marshal.ThrowExceptionForHR(Marshal.QueryInterface(o, in iid, out var p)); return p; }
    private static IntPtr Make(IntPtr o, int slot) { IntPtr r; Marshal.ThrowExceptionForHR(((delegate* unmanaged<IntPtr, IntPtr*, int>)Slot(o, slot))(o, &r)); return r; }
    private static void Put(IntPtr o, int slot, IntPtr v) => Marshal.ThrowExceptionForHR(((delegate* unmanaged<IntPtr, IntPtr, int>)Slot(o, slot))(o, v));

    private static bool Ready()
    {
        if (_tried) return _interop != IntPtr.Zero;
        _tried = true;
        try
        {
            CreateDispatcherQueueController(new QueueOptions { Size = sizeof(QueueOptions), Thread = 2, Apartment = 0 }, out _);
            const string name = "Windows.UI.Composition.Compositor";
            WindowsCreateString(name, name.Length, out var s);
            RoActivateInstance(s, out var o);
            WindowsDeleteString(s);
            _compositor = As(o, ICompositor); _compositor3 = As(o, ICompositor3); _compositor7 = As(o, ICompositor7);
            _interop = As(o, IDesktopInterop);
            Marshal.Release(o);
        }
        catch (Exception e) { Log.Write("live glass, using the wallpaper instead", e); }
        return _interop != IntPtr.Zero;
    }

    /// <summary>Whether this computer has live glass at all.</summary>
    public static bool Works => Ready();

    /// <summary>Null when this Windows cannot do it; the panels then blur the wallpaper themselves.</summary>
    public static LiveGlass? Create()
    {
        if (Glass.Light || !Ready()) return null;
        var g = new LiveGlass();
        try
        {
            const uint noBitmap = 0x00200000, noActivate = 0x08000000, tool = 0x80, transparent = 0x20, popup = 0x80000000;
            g._window = CreateWindowExW(noBitmap | noActivate | tool | transparent, "Static", "", popup, 0, 0, 1, 1, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
            int on = 1; Marshal.ThrowExceptionForHR(DwmSetWindowAttribute(g._window, 17, ref on, 4)); // lets the window use the picture behind it
            IntPtr t;
            Marshal.ThrowExceptionForHR(((delegate* unmanaged<IntPtr, IntPtr, int, IntPtr*, int>)Slot(_interop, 3))(_interop, g._window, 0, &t));
            g._target = As(t, ITarget); Marshal.Release(t);
            g._sprite = Make(_compositor, 22);
            g._visual = As(g._sprite, IVisual);
            var backdrop = Make(_compositor3, 6);
            var brush = As(backdrop, IBrush);
            Put(g._sprite, 7, brush);
            Marshal.Release(brush); Marshal.Release(backdrop);
            Put(g._target, 7, g._visual);
            g.Fade(0);
            return g;
        }
        catch (Exception e) { Log.Write("live glass", e); g.Dispose(); return null; }
    }

    public void Place(IntPtr above, int x, int y, int w, int h, float radius, float opacity, bool order, bool hangs = false)
    {
        if (opacity < 0.004f) { Hide(); return; }
        bool sized = w != _w || h != _h || radius != _radius, moved = x != _x || y != _y;
        if (sized)
        {
            var size = new V2 { X = w, Y = h }; var r = new V2 { X = radius, Y = radius };
            ((delegate* unmanaged<IntPtr, V2, int>)Slot(_visual, 36))(_visual, size);
            IntPtr clip;
            Marshal.ThrowExceptionForHR(((delegate* unmanaged<IntPtr, float, float, float, float, V2, V2, V2, V2, IntPtr*, int>)Slot(_compositor7, 10))(_compositor7, 0, hangs ? -radius : 0, w, h, r, r, r, r, &clip));
            var c = As(clip, IClip); Put(_visual, 15, c); Marshal.Release(c); Marshal.Release(clip);
        }
        if (opacity != _opacity) Fade(opacity);
        if (sized || moved || order || !_shown) Native.SetWindowPos(_window, above, x, y, w, h, 0x250); // no activation, shown, keep owner order
        (_x, _y, _w, _h, _radius, _opacity, _shown) = (x, y, w, h, radius, opacity, true);
    }

    private void Fade(float opacity) { _opacity = opacity; ((delegate* unmanaged<IntPtr, float, int>)Slot(_visual, 23))(_visual, opacity); }

    /// <summary>Clear as well as hidden: a window shows its last picture for a moment when it comes back.</summary>
    public void Hide() { if (!_shown) return; _shown = false; Fade(0); Native.SetWindowPos(_window, IntPtr.Zero, 0, 0, 0, 0, 0x97); }

    public void Dispose()
    {
        if (_window != IntPtr.Zero) DestroyWindow(_window);
        foreach (var p in new[] { _visual, _sprite, _target }) if (p != IntPtr.Zero) Marshal.Release(p);
        _window = _visual = _sprite = _target = IntPtr.Zero;
    }
}
