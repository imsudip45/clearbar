using System.Text.Json;
using System.Text.Json.Serialization;
using System.Windows;
using System.Windows.Media;

namespace Clearbar;

public sealed class Falling
{
    public string Shape { get; set; } = "dot";
    public string[] Colours { get; set; } = Array.Empty<string>();
    /// <summary>For every 300 points of width.</summary>
    public int Count { get; set; } = 8;
    public double[] Size { get; set; } = { 3, 6 };
    /// <summary>From one edge to the other. 0: they stay where they are and twinkle.</summary>
    public double Seconds { get; set; } = 10;
    public double Sway { get; set; }
    public bool Rise { get; set; }
    public bool Spin { get; set; }
}

/// <summary>A look for the bar: colours, the shape on the Start button, lights and things that fall. Only data, never a program.</summary>
public sealed class Pack
{
    public string Id { get; set; } = "";
    public string Name { get; set; } = "";
    public string About { get; set; } = "";
    public string? From { get; set; }
    public string? Until { get; set; }
    public string Light { get; set; } = "#FFFFFF";
    public string Deep { get; set; } = "#C3CCDA";
    public string Ink { get; set; } = "#0C121E";
    public string? Start { get; set; }
    public string[] Lights { get; set; } = Array.Empty<string>();
    public Falling? Fall { get; set; }

    [JsonIgnore] public bool InSeason
    {
        get
        {
            if (From == null || Until == null) return false;
            var today = DateTime.Now.ToString("MM-dd", System.Globalization.CultureInfo.InvariantCulture);
            bool after = string.CompareOrdinal(today, From) >= 0, before = string.CompareOrdinal(today, Until) <= 0;
            return string.CompareOrdinal(From, Until) <= 0 ? after && before : after || before; // some go past the end of the year
        }
    }

    private static bool Colour(string s) => s.Length == 7 && s[0] == '#' && s.Skip(1).All(Uri.IsHexDigit);

    /// <summary>The list can come from the internet, so everything in it is checked, and limited to what a small computer can draw.</summary>
    internal bool Check()
    {
        if (Id.Length is 0 or > 40 || !Id.All(c => char.IsAsciiLetterOrDigit(c) || c == '-') || Name.Length is 0 or > 40 || About.Length > 80) return false;
        if (!Colour(Light) || !Colour(Deep) || !Colour(Ink) || Lights.Length > 8 || !Lights.All(Colour)) return false;
        if (Start != null && !Shapes.Known(Start)) Start = null;
        if (Fall is { } f)
        {
            if (f.Colours.Length is 0 or > 8 || !f.Colours.All(Colour) || f.Size.Length != 2 || !Shapes.Known(f.Shape)) return false;
            f.Count = Math.Clamp(f.Count, 1, 18); f.Seconds = f.Seconds <= 0 ? 0 : Math.Clamp(f.Seconds, 4, 40); f.Sway = Math.Clamp(f.Sway, 0, 30);
            f.Size[0] = Math.Clamp(f.Size[0], 1, 14); f.Size[1] = Math.Clamp(f.Size[1], f.Size[0], 14);
        }
        return true;
    }
}

/// <summary>The shapes a pack can use, drawn in a square of 24.</summary>
internal static class Shapes
{
    private static readonly Dictionary<string, string> All = new()
    {
        ["dot"] = "M0,12 A12,12 0 1 1 24,12 A12,12 0 1 1 0,12 Z",
        ["ring"] = "F0 M0,12 A12,12 0 1 1 24,12 A12,12 0 1 1 0,12 Z M3,12 A9,9 0 1 0 21,12 A9,9 0 1 0 3,12 Z",
        ["paper"] = "M4,0 H20 V24 H4 Z",
        ["heart"] = "M12,22 C4,16 1,12 1,7.5 A5.8,5.8 0 0 1 12,5 A5.8,5.8 0 0 1 23,7.5 C23,12 20,16 12,22 Z",
        ["petal"] = "M12,0 C20,5 21,17 12,24 C3,17 4,5 12,0 Z",
        ["leaf"] = "M12,0 C22,6 21,16 13,20 L13,24 H11 L11,20 C3,16 2,6 12,0 Z",
        ["spark"] = "M12,0 C12.8,8 16,11.2 24,12 C16,12.8 12.8,16 12,24 C11.2,16 8,12.8 0,12 C8,11.2 11.2,8 12,0 Z",
        ["drop"] = "M12,1 C17,8 20,11.5 20,15.5 A8,8 0 0 1 4,15.5 C4,11.5 7,8 12,1 Z",
        ["flame"] = "M12.5,1 C13,6 19,9 19,15.5 A7,7 0 0 1 5,15.5 C5,12 7,10.5 8,8 C9.5,9 10,10 10,11.5 C12,9 13,5 12.5,1 Z",
        ["moon"] = "M15,2 A10.5,10.5 0 1 0 22.5,15.5 A8.6,8.6 0 0 1 15,2 Z",
        ["tree"] = "M12,1 L18,8.5 H15.5 L20,14.5 H16.8 L22,20 H13.5 V23.5 H10.5 V20 H2 L7.2,14.5 H4 L8.5,8.5 H6 Z",
        ["flower"] = "F1 M12,12 m-3.2,0 a3.2,3.2 0 1 0 6.4,0 a3.2,3.2 0 1 0 -6.4,0 Z M8,5 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z M15,10 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z M12.5,18 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z M3.5,18 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z M1,10 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z",
        ["flake"] = "M11,0 H13 V8.5 L20.8,4 L21.8,5.8 L14,10.3 V10.6 L14.4,12 L14,13.4 V13.7 L21.8,18.2 L20.8,20 L13,15.5 V24 H11 V15.5 L3.2,20 L2.2,18.2 L10,13.7 V13.4 L9.6,12 L10,10.6 V10.3 L2.2,5.8 L3.2,4 L11,8.5 Z"
    };
    private static readonly Dictionary<string, Geometry> Made = new();
    public static bool Known(string name) => All.ContainsKey(name);
    public static Geometry Get(string name) { if (Made.TryGetValue(name, out var g)) return g; g = Geometry.Parse(All[name]); g.Freeze(); return Made[name] = g; }
}

/// <summary>The packs there are: those that came with this version, and newer ones from clearbar's page.</summary>
internal static class Packs
{
    private sealed class Catalogue { public int Format { get; set; } public List<Pack> Packs { get; set; } = new(); }
    private static readonly JsonSerializerOptions Options = new(JsonSerializerDefaults.Web);
    private static string Saved => Path.Combine(Packaged.Folder, "packs.json");
    private const int Newest = 1; // the format this version understands
    public const string Season = "season";

    public static List<Pack> All { get; private set; } = new();
    /// <summary>The list, or the pack in use, is another one.</summary>
    public static event Action? Changed;

    public static void Load()
    {
        using var own = typeof(Packs).Assembly.GetManifestResourceStream("catalogue.json")!; using var reader = new StreamReader(own);
        All = Parse(reader.ReadToEnd());
        try { if (File.Exists(Saved)) Merge(Parse(File.ReadAllText(Saved))); } catch (Exception e) { Log.Write("packs", e); }
    }

    public static List<Pack> Parse(string json)
    {
        if (json.Length > 200_000) return new();
        var c = JsonSerializer.Deserialize<Catalogue>(json, Options);
        return c == null || c.Format > Newest ? new() : c.Packs.Where(p => p.Check()).DistinctBy(p => p.Id).Take(60).ToList();
    }

    private static void Merge(List<Pack> more) { if (more.Count > 0) All = more.Concat(All.Where(a => more.All(m => m.Id != a.Id))).ToList(); }

    /// <summary>A newer list, as text. Kept for the next start when it is sound.</summary>
    public static void Take(string json)
    {
        var more = Parse(json); if (more.Count == 0) return;
        Merge(more); try { Safely.Write(Saved, json); } catch (Exception e) { Log.Write("packs", e); }
        Theme.Apply(); Changed?.Invoke();
    }

    /// <summary>The one in use. Null for plain glass.</summary>
    public static Pack? Now => Theme.Now.Pack == Season ? All.FirstOrDefault(p => p.InSeason) : All.FirstOrDefault(p => p.Id == Theme.Now.Pack);

    public static void Use(string id) { Theme.Set(p => p.Pack = id); Changed?.Invoke(); }

    private static string _day = "";
    /// <summary>With "Seasonal", a new day can bring another pack.</summary>
    public static void NewDay() { var d = DateTime.Now.ToString("yyyy-MM-dd"); if (_day == d) return; bool first = _day == ""; _day = d; if (first || Theme.Now.Pack != Season) return; Theme.Apply(); Changed?.Invoke(); }
}
