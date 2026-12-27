using System.Net.NetworkInformation;
using System.Runtime.InteropServices;

namespace Clearbar;

/// <summary>One look at how busy the computer is. Speeds are in bytes a second; -1 means that there is no such thing here.</summary>
public sealed record Reading(double Cpu, double GHz, double MemoryUsed, double MemoryAll, double Disk, double DiskSpeed, double Down, double Up, double Gpu, int Processes, List<Busy> Programs);
/// <summary>A program with all its processes.</summary>
public sealed record Busy(string Path, string Image, string Name, List<int> Ids, double Cpu, long Memory);

/// <summary>Measures the way Task Manager does, with the counters of Windows. Only as much as somebody is looking at.</summary>
internal static class Vitals
{
    [DllImport("pdh", CharSet = CharSet.Unicode)] private static extern int PdhOpenQueryW(string? source, IntPtr data, out IntPtr query);
    [DllImport("pdh", CharSet = CharSet.Unicode)] private static extern int PdhAddEnglishCounterW(IntPtr query, string path, IntPtr data, out IntPtr counter);
    [DllImport("pdh")] private static extern int PdhCollectQueryData(IntPtr query);
    [DllImport("pdh")] private static extern int PdhGetFormattedCounterValue(IntPtr counter, uint format, IntPtr type, out VALUE v);
    [DllImport("pdh", CharSet = CharSet.Unicode)] private static extern int PdhGetFormattedCounterArrayW(IntPtr counter, uint format, ref int size, out int count, IntPtr items);
    [DllImport("pdh")] private static extern int PdhCloseQuery(IntPtr query);
    [StructLayout(LayoutKind.Explicit, Size = 16)] private struct VALUE { [FieldOffset(0)] public int Status; [FieldOffset(8)] public double Number; }
    [DllImport("ntdll")] private static extern int NtQuerySystemInformation(int what, IntPtr buffer, int size, out int needed);
    [DllImport("kernel32")] private static extern bool GlobalMemoryStatusEx(ref MEMORY m);
    [StructLayout(LayoutKind.Sequential)] private struct MEMORY { public int Size; public uint Load; public ulong All, Free, C, D, E, F, G; }
    private const uint Number = 0x200 | 0x8000; // as a double, and not cut off at 100

    private static readonly object Gate = new();
    private static IntPtr _query, _more, _cpu, _speed, _idle, _bytes, _gpu;
    private static readonly double BaseGHz = Convert.ToDouble(Microsoft.Win32.Registry.GetValue(@"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz", 0)) / 1000;

    /// <summary>For the bar: processor and memory in percent. The first answer after a pause has no processor yet.</summary>
    public static (double Cpu, double Memory) Quick() { lock (Gate) return (Cpu(), Memory() is var (used, all) ? 100 * used / all : 0); }

    private static double Cpu()
    {
        if (_query == IntPtr.Zero)
        {
            PdhOpenQueryW(null, IntPtr.Zero, out _query);
            PdhAddEnglishCounterW(_query, @"\Processor Information(_Total)\% Processor Utility", IntPtr.Zero, out _cpu);
            PdhAddEnglishCounterW(_query, @"\Processor Information(_Total)\% Processor Performance", IntPtr.Zero, out _speed);
        }
        PdhCollectQueryData(_query);
        return Math.Clamp(Get(_cpu), 0, 100);
    }
    private static double Get(IntPtr counter, double none = 0) => counter != IntPtr.Zero && PdhGetFormattedCounterValue(counter, Number, IntPtr.Zero, out var v) == 0 && v.Status is 0 or 1 && double.IsFinite(v.Number) ? v.Number : none;
    private static (double Used, double All) Memory() { var m = new MEMORY { Size = Marshal.SizeOf<MEMORY>() }; GlobalMemoryStatusEx(ref m); return (m.All - m.Free, Math.Max(1.0, m.All)); }

    /// <summary>Everything, for the page.</summary>
    public static Reading Whole()
    {
        lock (Gate)
        {
            if (_more == IntPtr.Zero)
            {
                PdhOpenQueryW(null, IntPtr.Zero, out _more);
                PdhAddEnglishCounterW(_more, @"\PhysicalDisk(_Total)\% Idle Time", IntPtr.Zero, out _idle);
                PdhAddEnglishCounterW(_more, @"\PhysicalDisk(_Total)\Disk Bytes/sec", IntPtr.Zero, out _bytes);
                if (PdhAddEnglishCounterW(_more, @"\GPU Engine(*)\Utilization Percentage", IntPtr.Zero, out _gpu) != 0) _gpu = IntPtr.Zero;
            }
            PdhCollectQueryData(_more);
            double cpu = Cpu(); var (used, all) = Memory(); var (down, up) = Net(); var (programs, count) = Programs();
            return new Reading(cpu, BaseGHz * Get(_speed, 100) / 100, used, all, Math.Clamp(100 - Get(_idle, 100), 0, 100), Get(_bytes), down, up, Gpu(), count, programs);
        }
    }

    /// <summary>When the page closes: what only it needs is let go.</summary>
    public static void Rest() { lock (Gate) { if (_more != IntPtr.Zero) PdhCloseQuery(_more); _more = _idle = _bytes = _gpu = IntPtr.Zero; _before.Clear(); _net = null; } }

    /// <summary>The busiest part of the graphics card counts, as in Task Manager. Each part is shared by many programs.</summary>
    private static double Gpu()
    {
        if (_gpu == IntPtr.Zero) return -1;
        int size = 0; PdhGetFormattedCounterArrayW(_gpu, Number, ref size, out _, IntPtr.Zero);
        if (size <= 0) return -1;
        var items = Marshal.AllocHGlobal(size);
        try
        {
            if (PdhGetFormattedCounterArrayW(_gpu, Number, ref size, out int n, items) != 0) return 0;
            var parts = new Dictionary<string, double>();
            for (int i = 0; i < n; i++)
            {
                var item = items + i * 24; if (Marshal.ReadInt32(item + 8) is not (0 or 1)) continue;
                double v = BitConverter.Int64BitsToDouble(Marshal.ReadInt64(item + 16)); if (!(v > 0)) continue;
                var name = Marshal.PtrToStringUni(Marshal.ReadIntPtr(item)) ?? ""; int at = name.IndexOf("luid", StringComparison.Ordinal); if (at < 0) continue;
                name = name[at..]; parts[name] = parts.GetValueOrDefault(name) + v;
            }
            return parts.Count == 0 ? 0 : Math.Clamp(parts.Values.Max(), 0, 100);
        }
        finally { Marshal.FreeHGlobal(items); }
    }

    private static (long Down, long Up, long At)? _net;
    private static (double Down, double Up) Net()
    {
        long down = 0, up = 0, now = Environment.TickCount64;
        foreach (var n in NetworkInterface.GetAllNetworkInterfaces())
            try { if (n.OperationalStatus == OperationalStatus.Up && n.NetworkInterfaceType is NetworkInterfaceType.Ethernet or NetworkInterfaceType.Wireless80211 && n.GetIPProperties().GatewayAddresses.Count > 0) { var s = n.GetIPStatistics(); down += s.BytesReceived; up += s.BytesSent; } } catch (NetworkInformationException) { }
        var before = _net; _net = (down, up, now);
        if (before is not var (d, u, at) || now <= at || down < d || up < u) return (0, 0);
        double seconds = (now - at) / 1000.0; return ((down - d) / seconds, (up - u) / seconds);
    }

    // ---- programs ----

    private static readonly Dictionary<int, long> _before = new(); private static long _beforeAt;
    private static readonly Dictionary<(int, long), (string Path, string Name)> Known = new();
    private static readonly Dictionary<string, string> Names = new(StringComparer.OrdinalIgnoreCase);

    private static unsafe (List<Busy>, int) Programs()
    {
        const int processes = 5, tooSmall = unchecked((int)0xC0000004);
        int size = 600_000; IntPtr buffer;
        while (true)
        {
            buffer = Marshal.AllocHGlobal(size); int r = NtQuerySystemInformation(processes, buffer, size, out int needed);
            if (r == 0) break;
            Marshal.FreeHGlobal(buffer); if (r != tooSmall || size > 50_000_000) return (new(), 0);
            size = Math.Max(size * 2, needed + 65536);
        }
        try
        {
            var all = new List<(int Id, string Path, string Image, string Name, double Cpu, long Memory)>(); var now = new Dictionary<int, long>(); var alive = new HashSet<(int, long)>();
            long at = System.Diagnostics.Stopwatch.GetTimestamp(); double span = _before.Count == 0 ? 0 : System.Diagnostics.Stopwatch.GetElapsedTime(_beforeAt, at).Ticks * (double)Environment.ProcessorCount; int count = 0;
            for (var p = (byte*)buffer; ; p += *(int*)p)
            {
                int id = (int)*(long*)(p + 0x50);
                if (id != 0)
                {
                    count++;
                    long time = *(long*)(p + 0x28) + *(long*)(p + 0x30), born = *(long*)(p + 0x20); now[id] = time;
                    int length = *(ushort*)(p + 0x38); var text = *(char**)(p + 0x40); var image = length > 0 && text != null ? new string(text, 0, length / 2) : "System";
                    if (!Known.TryGetValue((id, born), out var who)) { var path = Native.Program((uint)id).Path; Known[(id, born)] = who = (path, NameOf(path, image)); }
                    alive.Add((id, born));
                    double cpu = span > 0 && _before.TryGetValue(id, out var old) && time >= old ? 100 * (time - old) / span : 0;
                    all.Add((id, who.Path, image, who.Name, cpu, *(long*)(p + 8)));
                }
                if (*(int*)p == 0) break;
            }
            foreach (var gone in Known.Keys.Where(k => !alive.Contains(k)).ToList()) Known.Remove(gone);
            _before.Clear(); foreach (var (id, time) in now) _before[id] = time; _beforeAt = at;
            return (all.GroupBy(x => x.Path.Length > 0 ? x.Path : x.Image, StringComparer.OrdinalIgnoreCase).Select(g => new Busy(g.First().Path, g.First().Image, g.First().Name, g.Select(x => x.Id).ToList(), Math.Min(100, g.Sum(x => x.Cpu)), g.Sum(x => x.Memory))).ToList(), count);
        }
        finally { Marshal.FreeHGlobal(buffer); }
    }

    private static string NameOf(string path, string image)
    {
        var key = path.Length > 0 ? path : image; if (Names.TryGetValue(key, out var name)) return name;
        name = "";
        if (path.Length > 0) try { name = System.Diagnostics.FileVersionInfo.GetVersionInfo(path).FileDescription?.Trim() ?? ""; } catch (IOException) { }
        if (name.Length == 0) name = image.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) ? image[..^4] : image;
        return Names[key] = name;
    }
}
