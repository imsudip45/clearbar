using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Clearbar;

/// <summary>Small, blurred copies of the wallpaper, one for each screen. The panels show the part that lies behind them.</summary>
internal static class Glass
{
    [ComImport, Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDesktopWallpaper
    {
        void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? m, [MarshalAs(UnmanagedType.LPWStr)] string w);
        void GetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? m, [MarshalAs(UnmanagedType.LPWStr)] out string w);
        void GetMonitorDevicePathAt(uint i, [MarshalAs(UnmanagedType.LPWStr)] out string m);
        void GetMonitorDevicePathCount(out uint n);
        void GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)] string m, out Native.RECT r);
        void SetBackgroundColor(uint c);
        void GetBackgroundColor(out uint c);
        void SetPosition(int p);
        void GetPosition(out int p);
    }
    [ComImport, Guid("C2CF3110-460E-4fc1-B9D0-8A1C0C9CC4BD")] private class DesktopWallpaper { }

    private const int Shrink = 8;

    /// <summary>
    /// Light mode: the glass is a still, blurred piece of the wallpaper, without shadow, so that it needs no graphics card.
    /// Chosen by itself where graphics are weak or missing, or Windows' transparency effects are off. "--light" forces it.
    /// </summary>
    public static bool Light { get; private set; }
    public static void Choose(bool forced)
    {
        if (forced) RenderOptions.ProcessRenderMode = System.Windows.Interop.RenderMode.SoftwareOnly;
        bool plain = Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", 1) is 0;
        Light = forced || plain || RenderCapability.Tier >> 16 < 2 || SystemParameters.IsRemoteSession;
    }
    private static readonly Dictionary<string, (string Stamp, Native.RECT Place, BitmapSource Image)> Screen = new();
    /// <summary>The one of the main screen.</summary>
    public static BitmapSource? Image { get; private set; }
    public static event Action? Changed;

    /// <summary>A made-up wallpaper, for pictures.</summary>
    public static void Sample()
    {
        const int w = 240, h = 135; var v = new DrawingVisual();
        using (var g = v.RenderOpen())
        {
            g.DrawRectangle(new LinearGradientBrush(Color.FromRgb(0x2B, 0x3F, 0x8F), Color.FromRgb(0x10, 0x16, 0x33), 70), null, new Rect(0, 0, w, h));
            foreach (var (x, y, r, c) in new[] { (190.0, 30.0, 90.0, Color.FromRgb(0xB0, 0x6A, 0xD6)), (40.0, 110.0, 80.0, Color.FromRgb(0x2F, 0x9C, 0xB8)) }) g.DrawEllipse(new RadialGradientBrush(Color.FromArgb(0xB0, c.R, c.G, c.B), Color.FromArgb(0, c.R, c.G, c.B)), null, new Point(x, y), r, r);
        }
        var t = new RenderTargetBitmap(w, h, 96, 96, PixelFormats.Pbgra32); t.Render(v); t.Freeze(); Image = t; Screen.Clear();
    }

    /// <summary>Reads the wallpaper again if it is a different one. Costs next to nothing when it is not.</summary>
    public static void Refresh()
    {
        try
        {
            var all = Screens.All(); bool other = false;
            foreach (var gone in Screen.Keys.Except(all.Select(s => s.Name)).ToList()) Screen.Remove(gone);
            foreach (var (name, screen, first) in all)
            {
                if (!first && !Light && LiveGlass.Works) continue; // the live glass needs none; the main one is kept in case it fails
                var (file, colour, position) = Current(screen);
                var stamp = $"{file}|{(File.Exists(file) ? File.GetLastWriteTimeUtc(file).Ticks : 0)}|{colour}|{position}|{screen.Left},{screen.Top}|{screen.Width}x{screen.Height}";
                if (!Screen.TryGetValue(name, out var had) || had.Stamp != stamp)
                {
                    Screen[name] = had = (stamp, screen, Render(file, colour, position, screen.Width / Shrink, screen.Height / Shrink));
                    other = true;
                }
                if (first) Image = had.Image;
            }
            if (other) Changed?.Invoke();
        }
        catch (Exception e) { Log.Write("wallpaper", e); }
    }

    private static (string File, uint Colour, int Position) Current(Native.RECT screen)
    {
        var d = (IDesktopWallpaper)new DesktopWallpaper();
        string? monitor = null;
        d.GetMonitorDevicePathCount(out var n);
        for (uint i = 0; i < n; i++)
            try
            {
                d.GetMonitorDevicePathAt(i, out var m);
                d.GetMonitorRECT(m, out var r);
                if (r.Left == screen.Left && r.Top == screen.Top) monitor = m;
            }
            catch { /* a screen that is known but not connected */ }
        d.GetWallpaper(monitor, out var file);
        d.GetBackgroundColor(out var colour);
        d.GetPosition(out var position);
        return (file ?? "", colour, position);
    }

    private static BitmapSource Render(string file, uint c, int position, int w, int h)
    {
        var visual = new DrawingVisual();
        RenderOptions.SetBitmapScalingMode(visual, BitmapScalingMode.HighQuality);
        using (var g = visual.RenderOpen())
        {
            var back = Color.FromRgb((byte)c, (byte)(c >> 8), (byte)(c >> 16));
            g.DrawRectangle(new SolidColorBrush(back), null, new Rect(0, 0, w, h));
            if (File.Exists(file))
            {
                var img = new BitmapImage();
                img.BeginInit();
                img.CacheOption = BitmapCacheOption.OnLoad;
                img.CreateOptions = BitmapCreateOptions.IgnoreImageCache;
                img.DecodePixelWidth = w * 2;
                img.UriSource = new Uri(file);
                img.EndInit();
                const int stretch = 2, fit = 3;
                double sx = (double)w / img.PixelWidth, sy = (double)h / img.PixelHeight;
                double s = position == fit ? Math.Min(sx, sy) : Math.Max(sx, sy);
                var size = position == stretch ? new Size(w, h) : new Size(img.PixelWidth * s, img.PixelHeight * s);
                g.DrawImage(img, new Rect((w - size.Width) / 2, (h - size.Height) / 2, size.Width, size.Height));
            }
        }
        var target = new RenderTargetBitmap(w, h, 96, 96, PixelFormats.Pbgra32);
        target.Render(visual);
        var px = new byte[w * h * 4];
        target.CopyPixels(px, w * 4, 0);
        for (int pass = 0; pass < 3; pass++) { Blur(px, w, h, 4, w * 4, 3); Blur(px, h, w, w * 4, 4, 3); }
        var result = BitmapSource.Create(w, h, 96, 96, PixelFormats.Pbgra32, null, px, w * 4);
        result.Freeze();
        return result;
    }

    private static void Blur(byte[] px, int length, int lines, int step, int lineStep, int radius)
    {
        var line = new byte[length];
        for (int l = 0; l < lines; l++)
            for (int ch = 0; ch < 3; ch++)
            {
                int start = l * lineStep + ch, sum = 0;
                for (int i = 0; i < length; i++) line[i] = px[start + i * step];
                for (int i = -radius; i <= radius; i++) sum += line[Math.Clamp(i, 0, length - 1)];
                for (int i = 0; i < length; i++)
                {
                    px[start + i * step] = (byte)(sum / (2 * radius + 1));
                    sum += line[Math.Min(i + radius + 1, length - 1)] - line[Math.Max(i - radius, 0)];
                }
            }
    }

    public static Brush? Behind(FrameworkElement e)
    {
        if (Image == null || PresentationSource.FromVisual(e) == null || e.ActualWidth < 1) return null;
        Point a = e.PointToScreen(new Point(0, 0)), b = e.PointToScreen(new Point(e.ActualWidth, e.ActualHeight));
        var screen = Screens.At(new Point((a.X + b.X) / 2, (a.Y + b.Y) / 2));
        var image = Screen.Values.Where(s => Screens.Same(s.Place, screen)).Select(s => s.Image).FirstOrDefault(Image);
        var brush = new ImageBrush(image)
        {
            ViewboxUnits = BrushMappingMode.Absolute, Stretch = Stretch.Fill,
            Viewbox = new Rect((a.X - screen.Left) / Shrink, (a.Y - screen.Top) / Shrink, (b.X - a.X) / Shrink, (b.Y - a.Y) / Shrink)
        };
        brush.Freeze();
        return brush;
    }
}
