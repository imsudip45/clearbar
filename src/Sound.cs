using System.Runtime.InteropServices;

namespace Clearbar;

/// <summary>The devices sound can come out of, which one is in use, and Bluetooth ones being connected.</summary>
internal static class Outputs
{
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IEnumerator { void EnumAudioEndpoints(int flow, int states, out ICollection c); void GetDefaultAudioEndpoint(int flow, int role, out IDevice d); void GetDevice([MarshalAs(UnmanagedType.LPWStr)] string id, out IDevice d); }
    [ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface ICollection { void GetCount(out int n); void Item(int i, out IDevice d); }
    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDevice { void Activate(ref Guid iid, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); void OpenPropertyStore(int access, out IStore s); void GetId([MarshalAs(UnmanagedType.LPWStr)] out string id); void GetState(out int s); }
    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IStore { void GetCount(out int n); void GetAt(int i, out KEY k); void GetValue(ref KEY k, out VALUE v); }
    [StructLayout(LayoutKind.Sequential, Pack = 4)] private struct KEY { public Guid Set; public int Id; }
    [StructLayout(LayoutKind.Sequential)] private struct VALUE { public ushort Type, A, B, C; public IntPtr P, Q; }
    [DllImport("ole32")] private static extern int PropVariantClear(ref VALUE v);

    // Windows has no documented way to choose the output. This is the one its own Sound settings use, unchanged since Windows 7.
    [ComImport, Guid("870AF99C-171D-4F9E-AF0D-E63DF40C2BC9")] private class PolicyConfig { }
    [ComImport, Guid("F8679F50-850A-41CF-9C72-430F290290C8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IPolicyConfig
    {
        void A(); void B(); void C(); void D(); void E(); void F(); void G(); void H(); void I(); void J();
        [PreserveSig] int SetDefaultEndpoint([MarshalAs(UnmanagedType.LPWStr)] string id, int role);
    }

    [ComImport, Guid("2A07407E-6497-4A18-9787-32F79BD0D98F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface ITopology { void GetConnectorCount(out int n); void GetConnector(int i, out IConnector c); }
    [ComImport, Guid("9C2C4058-23F5-41DE-877A-DF3AF236A09E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IConnector { void GetType_(out int t); void GetDataFlow(out int f); void ConnectTo(IntPtr c); void Disconnect(); void IsConnected(out int b); void GetConnectedTo(out IConnector c); void GetConnectorIdConnectedTo([MarshalAs(UnmanagedType.LPWStr)] out string s); void GetDeviceIdConnectedTo([MarshalAs(UnmanagedType.LPWStr)] out string s); }
    [ComImport, Guid("28F54685-06FD-11D2-B27A-00A0C9223196"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IKsControl { [PreserveSig] int KsProperty(ref KSPROPERTY p, int size, IntPtr data, int dataSize, out int returned); }
    [StructLayout(LayoutKind.Sequential)] private struct KSPROPERTY { public Guid Set; public int Id, Flags; }

    public sealed record Output(string Id, string Name, bool Used);
    private const int Render = 0, All = 2, Active = 1, Unplugged = 8, Multimedia = 1;

    public static List<Output> Read()
    {
        var list = new List<Output>();
        try
        {
            var e = (IEnumerator)new Audio.Enumerator(); string used = "";
            try { e.GetDefaultAudioEndpoint(Render, Multimedia, out var d); d.GetId(out used); } catch (COMException) { /* none at all */ }
            e.EnumAudioEndpoints(Render, Active, out var all); all.GetCount(out var n);
            for (int i = 0; i < n; i++) { all.Item(i, out var d); d.GetId(out var id); list.Add(new Output(id, Name(d), id == used)); }
        }
        catch (Exception x) { Log.Write("sound devices", x); }
        return list;
    }

    private static string Name(IDevice d)
    {
        d.OpenPropertyStore(0, out var s); var k = new KEY { Set = new("A45C254E-DF1C-4EFD-8020-67D146A850E0"), Id = 14 };
        s.GetValue(ref k, out var v);
        try { return v.Type == 31 ? Marshal.PtrToStringUni(v.P) ?? "" : ""; } finally { PropVariantClear(ref v); }
    }

    public static void Use(string id)
    {
        try { var p = (IPolicyConfig)new PolicyConfig(); foreach (var role in new[] { 0, 1, 2 }) Marshal.ThrowExceptionForHR(p.SetDefaultEndpoint(id, role)); }
        catch (Exception e) { Log.Write("sound device", e); }
    }

    /// <summary>Connects or disconnects a Bluetooth headset or speaker, known by its name. False when it is no sound device.</summary>
    public static bool Bluetooth(string name, bool connect)
    {
        bool any = false;
        try
        {
            var e = (IEnumerator)new Audio.Enumerator();
            e.EnumAudioEndpoints(All, Active | Unplugged, out var all); all.GetCount(out var n);
            for (int i = 0; i < n; i++)
                try
                {
                    all.Item(i, out var d);
                    if (!Name(d).Contains(name, StringComparison.OrdinalIgnoreCase)) continue;
                    var iid = typeof(ITopology).GUID; d.Activate(ref iid, 1, IntPtr.Zero, out var t);
                    ((ITopology)t).GetConnector(0, out var c); c.GetDeviceIdConnectedTo(out var filter);
                    e.GetDevice(filter, out var f); iid = typeof(IKsControl).GUID; f.Activate(ref iid, 1, IntPtr.Zero, out var ks);
                    var p = new KSPROPERTY { Set = new("7FA06C40-B8F6-4C7E-8556-E8C33A12E54D"), Id = connect ? 0 : 1, Flags = 1 };
                    any |= ((IKsControl)ks).KsProperty(ref p, Marshal.SizeOf<KSPROPERTY>(), IntPtr.Zero, 0, out _) >= 0;
                }
                catch (COMException) { /* this one is not a Bluetooth device */ }
        }
        catch (Exception x) { Log.Write("Bluetooth sound", x); }
        return any;
    }
}

public sealed record BlueDevice(string Name, ulong Address, uint Kind, bool Connected, bool Paired)
{
    /// <summary>Headphones, speakers, headsets.</summary>
    public bool Sound => (Kind >> 8 & 31) == 4;
}

/// <summary>Bluetooth devices, by the documented functions of Windows. Some newer, low-energy devices are not among them.</summary>
internal static class Bluetooth
{
    [StructLayout(LayoutKind.Sequential)] private struct SEARCH { public int Size, Authenticated, Remembered, Unknown, Connected, Inquire; public byte Time; public IntPtr Radio; }
    [StructLayout(LayoutKind.Sequential)] private struct TIME { public ushort A, B, C, D, E, F, G, H; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct INFO { public int Size; public ulong Address; public uint Kind; public int Connected, Remembered, Authenticated; public TIME Seen, Used; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 248)] public string Name; }
    [DllImport("bthprops.cpl")] private static extern IntPtr BluetoothFindFirstDevice(ref SEARCH s, ref INFO i);
    [DllImport("bthprops.cpl")] private static extern bool BluetoothFindNextDevice(IntPtr find, ref INFO i);
    [DllImport("bthprops.cpl")] private static extern bool BluetoothFindDeviceClose(IntPtr find);
    [DllImport("bthprops.cpl")] private static extern int BluetoothAuthenticateDeviceEx(IntPtr owner, IntPtr radio, ref INFO i, IntPtr oob, int requirement);
    [DllImport("bthprops.cpl")] private static extern int BluetoothRemoveDevice(ref ulong address);

    /// <summary>The paired ones, or, with <paramref name="nearby"/>, also what answers around here. That takes about 8 seconds.</summary>
    public static List<BlueDevice> Read(bool nearby)
    {
        var list = new List<BlueDevice>();
        try
        {
            var s = new SEARCH { Size = Marshal.SizeOf<SEARCH>(), Authenticated = 1, Remembered = 1, Connected = 1, Unknown = nearby ? 1 : 0, Inquire = nearby ? 1 : 0, Time = 6 };
            var i = new INFO { Size = Marshal.SizeOf<INFO>() };
            var find = BluetoothFindFirstDevice(ref s, ref i);
            if (find == IntPtr.Zero) return list;
            do if (i.Name.Length > 0) list.Add(new BlueDevice(i.Name, i.Address, i.Kind, i.Connected != 0, i.Authenticated != 0)); while (BluetoothFindNextDevice(find, ref i));
            BluetoothFindDeviceClose(find);
        }
        catch (Exception e) { Log.Write("Bluetooth", e); }
        return list.OrderByDescending(d => d.Connected).ThenByDescending(d => d.Paired).ThenBy(d => d.Name).ToList();
    }

    /// <summary>Windows asks for the code itself, where one is needed.</summary>
    public static bool Pair(BlueDevice d, IntPtr owner) { var i = new INFO { Size = Marshal.SizeOf<INFO>(), Address = d.Address, Name = d.Name }; const int general = 4; return BluetoothAuthenticateDeviceEx(owner, IntPtr.Zero, ref i, IntPtr.Zero, general) == 0; }
    public static void Remove(BlueDevice d) { var a = d.Address; BluetoothRemoveDevice(ref a); }
}

/// <summary>
/// A warmer screen for the evening. Windows has no way for others to switch its own night light, so this is clearbar's:
/// the documented colour filter of the Magnifier functions. It ends when clearbar does.
/// </summary>
internal static class NightLight
{
    [DllImport("magnification")] private static extern bool MagInitialize();
    [DllImport("magnification")] private static extern bool MagSetFullscreenColorEffect(float[] matrix);
    private static bool _ready;

    /// <summary>What the settings say, shown. Warmth goes from 0 to 100.</summary>
    public static void Apply()
    {
        if (!Theme.Now.Night && !_ready) return;
        try
        {
            if (!_ready && !(_ready = MagInitialize())) return;
            double w = Theme.Now.Night ? 0.15 + Theme.Now.Warmth / 100.0 * 0.85 : 0;
            float green = (float)(1 - 0.32 * w), blue = (float)(1 - 0.68 * w);
            MagSetFullscreenColorEffect(new float[] { 1, 0, 0, 0, 0, 0, green, 0, 0, 0, 0, 0, blue, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1 });
        }
        catch (Exception e) { Log.Write("night light", e); }
    }
}
