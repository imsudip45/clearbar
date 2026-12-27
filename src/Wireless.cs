using System.Runtime.InteropServices;
using System.Security;

namespace Clearbar;

public sealed record Network(string Name, string Profile, int Signal, int Security, bool Near)
{
    public bool Saved => Profile.Length > 0;
    public bool Locked => Security > 1 && Security != Wireless.Owe;
    /// <summary>Needs a user name, a certificate or the like: only Windows' own page asks for these.</summary>
    public bool Work => Security is 3 or 6 or 8 or 11;
}

/// <summary>Wi-Fi networks, by the Native Wifi functions of Windows. Passwords go straight to Windows, which keeps them; clearbar does not.</summary>
internal static class Wireless
{
    internal const int Owe = 10;
    [DllImport("wlanapi")] private static extern int WlanOpenHandle(uint version, IntPtr reserved, out uint negotiated, out IntPtr client);
    [DllImport("wlanapi")] private static extern int WlanCloseHandle(IntPtr client, IntPtr reserved);
    [DllImport("wlanapi")] private static extern int WlanEnumInterfaces(IntPtr client, IntPtr reserved, out IntPtr list);
    [DllImport("wlanapi")] private static extern int WlanScan(IntPtr client, ref Guid card, IntPtr ssid, IntPtr data, IntPtr reserved);
    [DllImport("wlanapi")] private static extern int WlanGetAvailableNetworkList(IntPtr client, ref Guid card, uint flags, IntPtr reserved, out IntPtr list);
    [DllImport("wlanapi")] private static extern int WlanGetProfileList(IntPtr client, ref Guid card, IntPtr reserved, out IntPtr list);
    [DllImport("wlanapi", CharSet = CharSet.Unicode)] private static extern int WlanSetProfile(IntPtr client, ref Guid card, uint flags, string xml, string? security, bool overwrite, IntPtr reserved, out int reason);
    [DllImport("wlanapi", CharSet = CharSet.Unicode)] private static extern int WlanDeleteProfile(IntPtr client, ref Guid card, string name, IntPtr reserved);
    [DllImport("wlanapi")] private static extern int WlanConnect(IntPtr client, ref Guid card, ref PARAMETERS p, IntPtr reserved);
    [DllImport("wlanapi")] private static extern int WlanDisconnect(IntPtr client, ref Guid card, IntPtr reserved);
    [DllImport("wlanapi")] private static extern int WlanRegisterNotification(IntPtr client, uint source, bool ignoreSame, Notify? n, IntPtr context, IntPtr reserved, out uint before);
    [DllImport("wlanapi")] private static extern void WlanFreeMemory(IntPtr p);
    private delegate void Notify(IntPtr data, IntPtr context);
    [StructLayout(LayoutKind.Sequential)] private struct PARAMETERS { public int Mode; public IntPtr Profile, Ssid, Bssids; public int Type; public uint Flags; }
    [StructLayout(LayoutKind.Sequential)] private struct NOTIFICATION { public uint Source, Code; public Guid Card; public uint Size; public IntPtr Data; }

    /// <summary>Windows tells the names of networks nearby only while location is switched on.</summary>
    public sealed record State(bool Card, bool NeedsLocation, string? Connected, List<Network> Networks);

    private static T With<T>(T none, Func<IntPtr, Guid, int, T> use)
    {
        if (WlanOpenHandle(2, IntPtr.Zero, out _, out var client) != 0) return none;
        try
        {
            if (WlanEnumInterfaces(client, IntPtr.Zero, out var list) != 0) return none;
            try { return Marshal.ReadInt32(list) == 0 ? none : use(client, Marshal.PtrToStructure<Guid>(list + 8), Marshal.ReadInt32(list + 8 + 528)); }
            finally { WlanFreeMemory(list); }
        }
        finally { WlanCloseHandle(client, IntPtr.Zero); }
    }

    public static void Scan() => With(0, (c, card, _) => WlanScan(c, ref card, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero));

    public static State Read() => With(new State(false, false, null, new()), (c, card, state) =>
    {
        const int connectedState = 1, denied = 5;
        string? connected = state == connectedState ? NameOfConnection() : null;
        var all = new List<Network>();
        int result = WlanGetAvailableNetworkList(c, ref card, 0, IntPtr.Zero, out var list);
        if (result == 0)
            try
            {
                for (int i = 0, n = Marshal.ReadInt32(list); i < n; i++)
                {
                    var p = list + 8 + i * 628;
                    int length = Math.Clamp(Marshal.ReadInt32(p + 512), 0, 32); var raw = new byte[length]; Marshal.Copy(p + 516, raw, 0, length);
                    var name = System.Text.Encoding.UTF8.GetString(raw);
                    if (name.Length == 0) continue; // hidden
                    if ((Marshal.ReadInt32(p + 620) & 1) != 0) connected = name;
                    all.Add(new Network(name, Marshal.PtrToStringUni(p) ?? "", Marshal.ReadInt32(p + 604), Marshal.ReadInt32(p + 612), true));
                }
            }
            finally { WlanFreeMemory(list); }
        // A network with a saved profile is reported twice: with it and without.
        all = all.GroupBy(n => n.Name).Select(g => g.OrderByDescending(n => n.Saved).ThenByDescending(n => n.Signal).First()).ToList();
        if (result != 0) foreach (var profile in Profiles(c, card)) // better than nothing where the ones nearby are kept from us
            if (all.All(n => n.Profile != profile)) all.Add(new Network(profile, profile, 0, 0, false));
        return new State(true, result == denied, connected, all.OrderByDescending(n => n.Name == connected).ThenByDescending(n => n.Near).ThenByDescending(n => n.Signal).ToList());
    });

    private static List<string> Profiles(IntPtr c, Guid card)
    {
        var names = new List<string>();
        if (WlanGetProfileList(c, ref card, IntPtr.Zero, out var list) != 0) return names;
        for (int i = 0, n = Marshal.ReadInt32(list); i < n; i++) if (Marshal.PtrToStringUni(list + 8 + i * 516) is { Length: > 0 } s) names.Add(s);
        WlanFreeMemory(list);
        return names;
    }

    /// <summary>The name Windows shows for the network in use. It needs no location.</summary>
    private static string? NameOfConnection()
    {
        try
        {
            dynamic manager = Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("DCB00C01-570F-4A9B-8D69-199FDBA5723B"))!)!;
            const int connected = 1;
            foreach (dynamic n in manager.GetNetworks(connected)) return (string)n.GetName();
        }
        catch (Exception e) { Log.Write("network name", e); }
        return "Connected";
    }

    public static void Disconnect() => With(0, (c, card, _) => WlanDisconnect(c, ref card, IntPtr.Zero));
    public static void Forget(string profile) => With(0, (c, card, _) => WlanDeleteProfile(c, ref card, profile, IntPtr.Zero));

    /// <summary>Null when it worked, else a few words about why not. Takes up to 20 seconds.</summary>
    public static string? Connect(Network network, string? password) => With<string?>("No Wi-Fi adapter found", (c, card, _) =>
    {
        const int denied = 5;
        var profile = network.Profile; bool made = false;
        if (password != null || !network.Saved)
        {
            profile = network.Name; made = true;
            var xml = Profile(network, password);
            int r = WlanSetProfile(c, ref card, 0, xml, null, true, IntPtr.Zero, out var _);
            if (r == denied) r = WlanSetProfile(c, ref card, 2, xml, null, true, IntPtr.Zero, out var _); // for this user only
            if (r != 0) return "Incorrect password"; // too short, for one
        }
        using var done = new ManualResetEventSlim(); int reason = -1;
        Notify heard = (data, _) =>
        {
            var n = Marshal.PtrToStructure<NOTIFICATION>(data);
            const uint fromConnections = 8, complete = 10, failed = 11;
            if (n.Source != fromConnections || n.Code is not (complete or failed) || n.Data == IntPtr.Zero || n.Size < 564) return;
            reason = Marshal.ReadInt32(n.Data + 560); done.Set();
        };
        WlanRegisterNotification(c, 8, true, heard, IntPtr.Zero, IntPtr.Zero, out var _);
        var text = Marshal.StringToHGlobalUni(profile);
        try
        {
            var p = new PARAMETERS { Profile = text, Type = 1 };
            if (WlanConnect(c, ref card, ref p, IntPtr.Zero) != 0) reason = -2; else done.Wait(20000);
            if (reason == 0) return null;
            if (made && !network.Saved) WlanDeleteProfile(c, ref card, profile, IntPtr.Zero); // leave nothing behind that does not work
            return made && network.Locked ? "Unable to connect. Check the password." : "Unable to connect";
        }
        finally { WlanRegisterNotification(c, 0, true, null, IntPtr.Zero, IntPtr.Zero, out var _); Marshal.FreeHGlobal(text); GC.KeepAlive(heard); }
    });

    private static string Profile(Network n, string? password)
    {
        const int sae = 9;
        string name = SecurityElement.Escape(n.Name)!, hex = Convert.ToHexString(System.Text.Encoding.UTF8.GetBytes(n.Name));
        var (authentication, encryption) = n.Security switch { sae => ("WPA3SAE", "AES"), Owe => ("OWE", "AES"), 4 => ("WPAPSK", "TKIP"), _ when n.Locked => ("WPA2PSK", "AES"), _ => ("open", "none") };
        var key = password == null ? "" : $"<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{SecurityElement.Escape(password)}</keyMaterial></sharedKey>";
        return $"""
            <?xml version="1.0"?><WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1"><name>{name}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID></SSIDConfig>
            <connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>{authentication}</authentication><encryption>{encryption}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>
            """;
    }
}
