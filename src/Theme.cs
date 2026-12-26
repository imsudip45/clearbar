using System.Text.Json;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Clearbar;

public sealed class Preferences
{
    public string Glass { get; set; } = "Balanced";
    public string Highlight { get; set; } = "Platinum";
    public string Size { get; set; } = "Regular";
    public string Motion { get; set; } = "Smooth";
    /// <summary>Off unless you switch it on.</summary>
    public bool ReplaceTaskbar { get; set; }
    /// <summary>Off unless you switch it on.</summary>
    public bool TrayIcons { get; set; }
    /// <summary>What was opened from search, latest first. Shown as suggestions.</summary>
    public List<string> Recent { get; set; } = new();
}

/// <summary>The choices under Appearance, kept in settings.json beside the program.</summary>
internal static class Theme
{
    private static readonly string PathName = Path.Combine(AppContext.BaseDirectory, "settings.json");
    public static Preferences Now { get; private set; } = new();
    public static event Action? SizeChanged;

    public static readonly (string Name, double Bar, double Panel)[] Glasses = { ("Clear", 0.22, 0.42), ("Balanced", 0.38, 0.56), ("Deep", 0.66, 0.76) };
    /// <summary>Each goes from a light tone to a deeper one, like light on metal.</summary>
    public static readonly (string Name, string Light, string Colour)[] Highlights = { ("Platinum", "#FFFFFF", "#C3CCDA"), ("Ice", "#DDF0FF", "#8DBDF0"), ("Sapphire", "#8FB4FF", "#5684EC"), ("Sage", "#D3EADB", "#8DBFA3"), ("Rose gold", "#F8D9CF", "#D6A294") };
    public static readonly (string Name, double Scale)[] Sizes = { ("Compact", 0.84), ("Regular", 1), ("Large", 1.16) };

    /// <summary>How long movements take, compared with Smooth.</summary>
    public static readonly (string Name, double Time)[] Motions = { ("Quick", 0.6), ("Smooth", 1), ("Soft", 1.6) };

    public static double Time => Motions.FirstOrDefault(m => m.Name == Now.Motion, Motions[1]).Time;
    public static double Scale => Sizes.FirstOrDefault(s => s.Name == Now.Size, Sizes[1]).Scale;

    public static void Load()
    {
        try { if (File.Exists(PathName)) Now = JsonSerializer.Deserialize<Preferences>(File.ReadAllText(PathName)) ?? new(); } catch (Exception e) { Log.Write("settings", e); }
        if (Highlights.All(h => h.Name != Now.Highlight)) Now.Highlight = Highlights[0].Name; // a colour from an earlier version
        Application.Current.Resources["Grain"] = Grain();
        Apply();
    }

    public static void Set(Action<Preferences> change)
    {
        var size = Now.Size;
        change(Now); Save(); Apply();
        if (size != Now.Size) SizeChanged?.Invoke();
    }

    public static void Remember(string target)
    {
        Now.Recent.RemoveAll(r => r.Equals(target, StringComparison.OrdinalIgnoreCase));
        Now.Recent.Insert(0, target);
        if (Now.Recent.Count > 12) Now.Recent.RemoveRange(12, Now.Recent.Count - 12);
        Save();
    }

    private static void Save() { try { File.WriteAllText(PathName, JsonSerializer.Serialize(Now, new JsonSerializerOptions { WriteIndented = true })); } catch (Exception e) { Log.Write("settings", e); } }

    private static void Apply()
    {
        var r = Application.Current.Resources;
        var glass = Glasses.FirstOrDefault(g => g.Name == Now.Glass, Glasses[1]);
        var ink = Color.FromRgb(0x0C, 0x12, 0x1E);
        r["BarTint"] = Brush(ink, glass.Bar);
        r["PanelTint"] = Brush(ink, glass.Panel);
        var highlight = Highlights.FirstOrDefault(h => h.Name == Now.Highlight, Highlights[0]);
        var accent = (Color)ColorConverter.ConvertFromString(highlight.Colour);
        r["Accent"] = Metal(highlight.Light, highlight.Colour);
        r["AccentSoft"] = Brush(accent, 0.24);
    }

    public static Brush Metal(string light, string deep)
    {
        var b = new LinearGradientBrush((Color)ColorConverter.ConvertFromString(light), (Color)ColorConverter.ConvertFromString(deep), new Point(0, 0), new Point(1, 1)); b.Freeze();
        return b;
    }

    private static SolidColorBrush Brush(Color c, double opacity) { var b = new SolidColorBrush(Color.FromArgb((byte)(opacity * 255), c.R, c.G, c.B)); b.Freeze(); return b; }

    /// <summary>A faint grain, so that the blur doesn't look like plastic.</summary>
    private static Brush Grain()
    {
        const int n = 128;
        var px = new byte[n * n * 4]; var random = new Random(7);
        for (int i = 0; i < px.Length; i += 4) { byte a = (byte)random.Next(0, 11); px[i] = px[i + 1] = px[i + 2] = a; px[i + 3] = a; }
        var image = BitmapSource.Create(n, n, 96, 96, PixelFormats.Pbgra32, null, px, n * 4); image.Freeze();
        var b = new ImageBrush(image) { TileMode = TileMode.Tile, Viewport = new Rect(0, 0, n, n), ViewportUnits = BrushMappingMode.Absolute }; b.Freeze();
        return b;
    }
}
