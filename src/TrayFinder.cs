using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

namespace Clearbar;

/// <summary>
/// Finds the icons of programs that do not send them again when asked. Windows keeps a picture and a name of every tray icon
/// it has seen; whether one is there at this moment, and which window it belongs to, Windows tells when asked for its place.
/// Everything here only reads.
/// </summary>
internal static class TrayFinder
{
    [StructLayout(LayoutKind.Sequential)] private struct IDENTIFIER { public int Size; public IntPtr Window; public uint Id; public Guid Guid; }
    [DllImport("shell32")] private static extern int Shell_NotifyIconGetRect(ref IDENTIFIER i, out Native.RECT r);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string? cls, string? name);

    public sealed record Found(IntPtr Window, uint Process, uint Id, Guid Guid, string Program, string Tip, BitmapSource Image);

    /// <summary>Takes a moment, and asks Explorer: not for the thread that draws.</summary>
    public static List<Found> Seek(Func<string, uint, Guid, bool> known)
    {
        var list = new List<Found>();
        try
        {
            using var all = Registry.CurrentUser.OpenSubKey(@"Control Panel\NotifyIconSettings");
            int session = Process.GetCurrentProcess().SessionId;
            foreach (var n in all?.GetSubKeyNames() ?? Array.Empty<string>())
            {
                using var k = all!.OpenSubKey(n);
                if (k?.GetValue("ExecutablePath") is not string path || k.GetValue("IconSnapshot") is not byte[] { Length: > 0 } picture) continue;
                var guid = Guid.TryParse(k.GetValue("IconGuid") as string, out var g) ? g : Guid.Empty;
                if (guid == Guid.Empty && k.GetValue("UID") is not int) continue;
                uint id = k.GetValue("UID") is int u ? (uint)u : 0;
                var file = Path.GetFileName(path);
                if (Tray.IsWindowsOwn(guid) || known(file, id, guid)) continue;
                foreach (var p in Process.GetProcessesByName(Path.GetFileNameWithoutExtension(file)))
                    using (p)
                        if (p.SessionId == session && Owner(p.Id, id, guid) is var w && w != IntPtr.Zero && Picture(picture) is { } image)
                        { list.Add(new Found(w, (uint)p.Id, id, guid, file, k.GetValue("InitialTooltip") as string ?? "", image)); break; }
            }
        }
        catch (Exception e) { Log.Write("tray icons of Windows", e); }
        return list;
    }

    private static IntPtr Owner(int pid, uint id, Guid guid)
    {
        foreach (var parent in new[] { IntPtr.Zero, new IntPtr(-3) }) // ordinary windows, then those that only take messages
            for (var w = FindWindowExW(parent, IntPtr.Zero, null, null); w != IntPtr.Zero; w = FindWindowExW(parent, w, null, null))
            {
                Native.GetWindowThreadProcessId(w, out var owner);
                if (owner != pid || Native.Class(w) is "IME" or "MSCTFIME UI") continue;
                var i = new IDENTIFIER { Size = Marshal.SizeOf<IDENTIFIER>(), Window = w, Id = id, Guid = guid };
                if (Shell_NotifyIconGetRect(ref i, out _) == 0) return w;
            }
        return IntPtr.Zero;
    }

    private static BitmapSource? Picture(byte[] png)
    {
        try { var f = BitmapFrame.Create(new MemoryStream(png), BitmapCreateOptions.None, BitmapCacheOption.OnLoad); var b = Tray.Lighten(f); if (b.CanFreeze) b.Freeze(); return b; }
        catch { return null; }
    }

    // ---- how to pass on clicks ----

    public sealed record Way(uint Callback, int Version);
    private static readonly string Store = Path.Combine(AppContext.BaseDirectory, "tray.json");
    private static Dictionary<string, Way>? _ways;
    private static Dictionary<string, Way> Ways { get { if (_ways == null) { try { _ways = File.Exists(Store) ? JsonSerializer.Deserialize<Dictionary<string, Way>>(File.ReadAllText(Store)) : null; } catch { } _ways ??= new(); } return _ways; } }
    private static string Name(TrayIcon i) => $"{Path.GetFileName(i.Program).ToLowerInvariant()} {(i.Guid != Guid.Empty ? i.Guid.ToString() : i.Id.ToString())}";

    /// <summary>Which message a program wants for clicks is only said when it sends its icon. It is the same every time, so it is kept.</summary>
    public static void Learn(TrayIcon i)
    {
        if (i.Callback is 0 or >= 0xC000 || i.Program.Length == 0) return; // from 0xC000 on, Windows hands the numbers out anew each time
        var way = new Way(i.Callback, i.Version);
        if (Ways.TryGetValue(Name(i), out var old) && old == way) return;
        Ways[Name(i)] = way;
        try { File.WriteAllText(Store, JsonSerializer.Serialize(Ways, new JsonSerializerOptions { WriteIndented = true })); } catch (Exception e) { Log.Write("tray.json", e); }
    }

    public static void Recall(TrayIcon i) { if (i.Callback == 0 && Ways.TryGetValue(Name(i), out var w)) (i.Callback, i.Version) = (w.Callback, w.Version); }
}
