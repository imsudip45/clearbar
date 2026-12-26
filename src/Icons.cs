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
    public static ImageSource? Get(string shellPath) => Cache.GetOrAdd(shellPath, Load);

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

    private static ImageSource? Load(string path)
    {
        IntPtr hbm = IntPtr.Zero;
        try
        {
            var iid = typeof(IImageFactory).GUID;
            Native.SHCreateItemFromParsingName(path, IntPtr.Zero, ref iid, out var o);
            const int iconOnly = 4;
            if (((IImageFactory)o).GetImage(new Native.SIZE { W = 64, H = 64 }, iconOnly, out hbm) != 0) return null;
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
