using System.Net.NetworkInformation;
using System.Runtime.InteropServices;

namespace Clearbar;

/// <summary>Volume of the default speakers.</summary>
internal static class Audio
{
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IEnumerator { void EnumAudioEndpoints(int f, int s, out IntPtr d); void GetDefaultAudioEndpoint(int flow, int role, out IDevice d); }
    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDevice { void Activate(ref Guid iid, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
    [ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IVolume
    {
        void Register(IntPtr n); void Unregister(IntPtr n); void GetChannelCount(out uint n);
        void SetLevel(float v, ref Guid c); void SetScalar(float v, ref Guid c);
        void GetLevel(out float v); void GetScalar(out float v);
        void SetChannelLevel(uint n, float v, ref Guid c); void SetChannelScalar(uint n, float v, ref Guid c);
        void GetChannelLevel(uint n, out float v); void GetChannelScalar(uint n, out float v);
        void SetMute([MarshalAs(UnmanagedType.Bool)] bool m, ref Guid c); void GetMute([MarshalAs(UnmanagedType.Bool)] out bool m);
    }
    /// <summary>One class for all of clearbar: .NET keeps the object, and gives it out as the class that came first.</summary>
    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] internal class Enumerator { }

    private static IVolume? Default(int flow = 0)
    {
        try
        {
            ((IEnumerator)new Enumerator()).GetDefaultAudioEndpoint(flow, 1, out var d);
            var iid = typeof(IVolume).GUID;
            d.Activate(ref iid, 23, IntPtr.Zero, out var o);
            return (IVolume)o;
        }
        catch { return null; }
    }
    private static Guid _none = Guid.Empty;
    /// <summary>Null when there is nothing to play sound on.</summary>
    public static (int Percent, bool Muted)? Read()
    {
        try { var v = Default(); if (v == null) return null; v.GetScalar(out var s); v.GetMute(out var m); return ((int)Math.Round(s * 100), m); }
        catch { return null; }
    }
    /// <summary>Whether the microphone is muted. Null without one.</summary>
    public static bool? MicMuted() { try { var v = Default(1); if (v == null) return null; v.GetMute(out var m); return m; } catch { return null; } }
    public static void MuteMic(bool on) { try { Default(1)?.SetMute(on, ref _none); } catch { /* it has just been unplugged */ } }

    // ---- one volume for each program ----

    [ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface ISessions { void GetControl(IntPtr a, int b, out IntPtr c); void GetVolume(IntPtr a, int b, out IntPtr c); void GetEnumerator(out ISessionList l); }
    [ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface ISessionList { void GetCount(out int n); void GetSession(int i, [MarshalAs(UnmanagedType.IUnknown)] out object s); }
    [ComImport, Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface ISession
    {
        void GetState(out int s); void GetDisplayName(out IntPtr n); void SetDisplayName(IntPtr n, IntPtr c); void GetIconPath(out IntPtr p); void SetIconPath(IntPtr p, IntPtr c);
        void GetGrouping(out Guid g); void SetGrouping(IntPtr g, IntPtr c); void Register(IntPtr n); void Unregister(IntPtr n);
        void GetIdentifier(out IntPtr i); void GetInstance(out IntPtr i); void GetProcessId(out uint pid); [PreserveSig] int IsSystemSounds();
    }
    [ComImport, Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface ISessionVolume { void Set(float v, ref Guid c); void Get(out float v); void SetMute(int m, ref Guid c); void GetMute(out int m); }

    public sealed record Program(string Target, int Percent, Action<int> Set);
    /// <summary>The programs that have sound open right now.</summary>
    public static List<Program> Programs()
    {
        var list = new List<Program>();
        try
        {
            ((IEnumerator)new Enumerator()).GetDefaultAudioEndpoint(0, 1, out var d);
            var iid = typeof(ISessions).GUID; d.Activate(ref iid, 23, IntPtr.Zero, out var o);
            ((ISessions)o).GetEnumerator(out var all); all.GetCount(out var n);
            var found = new Dictionary<string, List<ISessionVolume>>(StringComparer.OrdinalIgnoreCase);
            for (int i = 0; i < n; i++)
            {
                all.GetSession(i, out var s); var session = (ISession)s;
                session.GetState(out var state); if (state == 2 || session.IsSystemSounds() == 0) continue;
                session.GetProcessId(out var pid); var (path, id) = Native.Program(pid);
                var target = id != null ? "shell:AppsFolder\\" + id : path; if (target.Length == 0) continue;
                if (!found.TryGetValue(target, out var v)) found[target] = v = new(); v.Add((ISessionVolume)s);
            }
            foreach (var (target, volumes) in found)
            {
                volumes[0].Get(out var level);
                list.Add(new Program(target, (int)Math.Round(level * 100), p => { foreach (var v in volumes) try { v.Set(p / 100f, ref _none); } catch { } }));
            }
        }
        catch (Exception e) { Log.Write("program volumes", e); }
        return list;
    }

    public static void Set(int percent) { try { Default()?.SetScalar(Math.Clamp(percent, 0, 100) / 100f, ref _none); } catch { } }
    public static void Mute(bool m) { try { Default()?.SetMute(m, ref _none); } catch { } }
}

/// <summary>Brightness of the built-in screen, through WMI. Outside screens do not answer to this.</summary>
internal static class Brightness
{
    private static readonly object Gate = new();
    private static int _wanted = -1, _busy;

    /// <summary>Windows now and then refuses a call that follows closely on another, so each gets a few tries.</summary>
    private static T Ask<T>(string query, Func<dynamic, T> use)
    {
        for (int attempt = 1; ; attempt++)
            try
            {
                lock (Gate)
                {
                    dynamic locator = Activator.CreateInstance(Type.GetTypeFromProgID("WbemScripting.SWbemLocator")!)!;
                    return use(locator.ConnectServer(".", "root\\wmi").ExecQuery(query).ItemIndex(0));
                }
            }
            catch when (attempt < 5) { Thread.Sleep(120 * attempt); }
    }
    /// <summary>Not through dynamic: it remembers the method of the first object, and WMI refuses that for the next one.</summary>
    private static void Call(object o, string method, params object[] values) => o.GetType().InvokeMember(method, System.Reflection.BindingFlags.InvokeMethod, null, o, values);

    private static object? Get(object o, string property) => o.GetType().InvokeMember(property, System.Reflection.BindingFlags.GetProperty, null, o, null);

    /// <summary>Null when there is no built-in screen.</summary>
    public static Task<int?> Read() => Task.Run(() => { try { return (int?)Ask<int>("SELECT * FROM WmiMonitorBrightness WHERE Active=TRUE", o => Convert.ToInt32(Get(o, "CurrentBrightness"))); } catch { return null; } });
    public static void Set(int percent)
    {
        Volatile.Write(ref _wanted, percent);
        if (Interlocked.Exchange(ref _busy, 1) == 1) return;
        Task.Run(() =>
        {
            int done = -1;
            try
            {
                do
                {
                    done = Volatile.Read(ref _wanted); int value = done;
                    Ask<bool>("SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE", o => { Call(o, "WmiSetBrightness", 1, value); return true; });
                } while (done != Volatile.Read(ref _wanted));
            }
            catch (Exception e) { Log.Write("brightness", e); }
            finally { Volatile.Write(ref _busy, 0); }
            if (done >= 0 && done != Volatile.Read(ref _wanted)) Set(Volatile.Read(ref _wanted)); // moved again just as we finished
        });
    }
}

internal static class Machine
{
    /// <summary>Null on a computer without a battery.</summary>
    public static (int Percent, bool Charging)? Battery()
        => Native.GetSystemPowerStatus(out var p) && (p.Flag & 128) == 0 && p.Percent <= 100 ? (p.Percent, p.AC == 1) : null;

    public static (bool Wifi, bool Cable) Network()
    {
        bool wifi = false, cable = false;
        foreach (var n in NetworkInterface.GetAllNetworkInterfaces())
        {
            if (n.OperationalStatus != OperationalStatus.Up || n.GetIPProperties().GatewayAddresses.Count == 0) continue;
            if (n.NetworkInterfaceType == NetworkInterfaceType.Wireless80211) wifi = true;
            else if (n.NetworkInterfaceType == NetworkInterfaceType.Ethernet) cable = true;
        }
        return (wifi, cable);
    }

    public static bool Bluetooth()
    {
        try
        {
            int size = 4;
            var find = Native.BluetoothFindFirstRadio(ref size, out var radio);
            if (find == IntPtr.Zero) return false;
            Native.CloseHandle(radio); Native.BluetoothFindRadioClose(find);
            return true;
        }
        catch { return false; }
    }
}
