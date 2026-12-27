using System.Windows.Markup;
using System.Windows.Media;

namespace Clearbar;

/// <summary>The icons of Windows 11 itself (Segoe Fluent Icons, part of Windows), as shapes, so that they take any colour and size.</summary>
internal static class Glyphs
{
    private static readonly Dictionary<string, int> Codes = new()
    {
        ["Search"] = 0xE721, ["Wifi"] = 0xE701, ["Cable"] = 0xE839, ["Offline"] = 0xF384, ["Web"] = 0xE774, ["Bluetooth"] = 0xE702,
        ["Sound"] = 0xE767, ["Sound0"] = 0xE992, ["Sound1"] = 0xE993, ["Sound2"] = 0xE994, ["Sound3"] = 0xE995, ["Mute"] = 0xE74F,
        ["NightLight"] = 0xF08C, ["Sleep"] = 0xE708, ["Power"] = 0xE7E8, ["Lock"] = 0xE72E, ["Restart"] = 0xE777, ["SwitchUser"] = 0xE748, ["SignOut"] = 0xF3B1, ["Bell"] = 0xEA8F, ["Packs"] = 0xE790, ["Update"] = 0xE896, ["Info"] = 0xE946, ["Mic"] = 0xE720, ["MicOff"] = 0xEC54, ["Awake"] = 0xEC32, ["Flight"] = 0xE709, ["Snip"] = 0xE7A8, ["Project"] = 0xEBC6, ["Cast"] = 0xEC15, ["Clipboard"] = 0xE77F, ["Emoji"] = 0xE76E, ["Edit"] = 0xE70F, ["Less"] = 0xE738, ["Calendar"] = 0xE787, ["Down"] = 0xE70D, ["Brightness"] = 0xE706, ["Devices"] = 0xE772, ["Disk"] = 0xEDA2, ["Keyboard"] = 0xE765, ["Clock"] = 0xE916, ["Options"] = 0xE9E9, ["Speaker"] = 0xE7F5, ["Headphones"] = 0xE7F6, ["Wifi1"] = 0xE872, ["Wifi2"] = 0xE873, ["Wifi3"] = 0xE874, ["Settings"] = 0xE713,
        ["Appearance"] = 0xE790, ["Personalise"] = 0xE771, ["Glass"] = 0xE81E, ["Highlight"] = 0xE7E6, ["Size"] = 0xE740, ["Motion"] = 0xEC4A, ["Start"] = 0xE768, ["Display"] = 0xE7F4, ["Taskbar"] = 0xE90E,
        ["Window"] = 0xE737, ["New"] = 0xE710, ["Open"] = 0xE8A7, ["Pin"] = 0xE718, ["Unpin"] = 0xE77A, ["Close"] = 0xE711, ["More"] = 0xE712,
        ["Admin"] = 0xE7EF, ["Folder"] = 0xE838, ["TaskManager"] = 0xE9D9, ["Sum"] = 0xE8EF, ["Right"] = 0xE76C, ["Up"] = 0xE70E, ["Left"] = 0xE76B, ["Check"] = 0xE73E,
        ["File"] = 0xE7C3, ["Bin"] = 0xE74D
    };
    private static readonly Dictionary<int, Geometry> Made = new();
    private static readonly GlyphTypeface? Font = Find("Segoe Fluent Icons") ?? Find("Segoe MDL2 Assets");

    private static GlyphTypeface? Find(string name) => new Typeface(name).TryGetGlyphTypeface(out var g) && g.CharacterToGlyphMap.ContainsKey(0xE721) ? g : null;

    public static Geometry Get(string name) => Get(Codes[name]);

    public static Geometry Battery(int percent, bool charging)
    {
        int tenth = Math.Clamp((int)Math.Round(percent / 10.0), 0, 10);
        return Get(charging ? tenth switch { 10 => 0xEA93, 9 => 0xE83E, _ => 0xE85A + tenth } : tenth == 10 ? 0xE83F : 0xE850 + tenth);
    }

    public static Geometry Volume(int percent, bool muted) => Get(muted ? "Mute" : percent == 0 ? "Sound0" : percent < 34 ? "Sound1" : percent < 67 ? "Sound2" : "Sound3");

    private static Geometry Get(int code)
    {
        if (Made.TryGetValue(code, out var g)) return g;
        g = Geometry.Empty;
        if (Font != null && Font.CharacterToGlyphMap.TryGetValue(code, out var index))
        {
            const double em = 24;
            g = Font.GetGlyphOutline(index, em, em).Clone();
            g.Transform = new TranslateTransform((em - Font.AdvanceWidths[index] * em) / 2, Font.Baseline * em + (em - Font.Height * em) / 2);
            g.Freeze();
        }
        return Made[code] = g;
    }
}

/// <summary>{c:Glyph Search} in XAML.</summary>
[MarkupExtensionReturnType(typeof(Geometry))]
public sealed class GlyphExtension(string name) : MarkupExtension { public override object ProvideValue(IServiceProvider p) => Glyphs.Get(name); }
