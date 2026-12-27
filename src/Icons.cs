using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Clearbar;

/// <summary>Icons and display names, as Windows itself shows them.</summary>
internal static class Icons
{
    [ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IImageFactory { [PreserveSig] int GetImage(Native.SIZE size, int flags, out IntPtr bitmap); }

    [ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellItem
    {
        void BindToHandler(IntPtr c, ref Guid b, ref Guid r, out IntPtr o);
        void GetParent(out IShellItem i);
        void GetDisplayName(int kind, [MarshalAs(UnmanagedType.LPWStr)] out string name);
    }

    private static readonly ConcurrentDictionary<string, ImageSource?> Cache = new(StringComparer.OrdinalIgnoreCase);

    public static bool TryGet(string shellPath, out ImageSource? icon) => Cache.TryGetValue(shellPath, out icon);
    public static ImageSource? Get(string shellPath) => Cache.GetOrAdd(shellPath, p => Load(p, 64));

    private static readonly ConcurrentDictionary<string, ImageSource?> Large = new(StringComparer.OrdinalIgnoreCase);
    /// <summary>For the dock, where icons grow.</summary>
    public static ImageSource? Big(string shellPath) => Large.GetOrAdd(shellPath, p => Fresh(p));
    /// <summary>As it looks now: some icons change, such as that of the recycle bin. A small picture lost in a large one is no use, so then the usual size is taken.</summary>
    public static ImageSource? Fresh(string shellPath) => Load(shellPath, 144) is BitmapSource s && Fills(s) ? s : Load(shellPath, 64);

    private static bool Fills(BitmapSource s)
    {
        int w = s.PixelWidth, h = s.PixelHeight, left = w, right = -1, top = h, bottom = -1; var px = new byte[w * h * 4]; s.CopyPixels(px, w * 4, 0);
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) if (px[(y * w + x) * 4 + 3] > 24) { left = Math.Min(left, x); right = Math.Max(right, x); top = Math.Min(top, y); bottom = Math.Max(bottom, y); }
        return Math.Max(right - left, bottom - top) > 0.6 * w;
    }

    public static string? Name(string shellPath)
    {
        try
        {
            var iid = typeof(IShellItem).GUID;
            Native.SHCreateItemFromParsingName(shellPath, IntPtr.Zero, ref iid, out var o);
            ((IShellItem)o).GetDisplayName(0, out var name);
            return name;
        }
        catch { return null; }
    }

    private static ImageSource? Load(string path, int size)
    {
        IntPtr hbm = IntPtr.Zero;
        try
        {
            var iid = typeof(IImageFactory).GUID;
            Native.SHCreateItemFromParsingName(path, IntPtr.Zero, ref iid, out var o);
            const int iconOnly = 4;
            if (((IImageFactory)o).GetImage(new Native.SIZE { W = size, H = size }, iconOnly, out hbm) != 0) return null;
            if (Native.GetObject(hbm, Marshal.SizeOf<Native.DIBSECTION>(), out var d) == 0 || d.Bm.Bits == IntPtr.Zero || d.Bm.BitsPixel != 32) return null;
            int stride = d.Bm.WidthBytes, h = d.Bm.Height;
            var px = new byte[stride * h];
            for (int y = 0; y < h; y++)
                Marshal.Copy(d.Bm.Bits + (d.Bmih.Height > 0 ? h - 1 - y : y) * stride, px, y * stride, stride);
            var image = BitmapSource.Create(d.Bm.Width, h, 96, 96, PixelFormats.Pbgra32, null, px, stride);
            image.Freeze();
            return image;
        }
        catch { return null; }
        finally { if (hbm != IntPtr.Zero) Native.DeleteObject(hbm); }
    }
}
