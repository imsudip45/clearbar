using System.Runtime.InteropServices;
using System.Text;

namespace Clearbar;

/// <summary>
/// What differs when clearbar comes from the Microsoft Store. Its own folder is read-only then, so its files go into a folder of
/// the user's, which Windows removes along with the app.
/// </summary>
internal static class Packaged
{
    [DllImport("kernel32", CharSet = CharSet.Unicode)] private static extern int GetCurrentPackagePath(ref int length, StringBuilder? path);

    /// <summary>Compares the folder too: a program started by another Store app can be taken for a part of that one.</summary>
    public static bool Is { get; } = Find();
    /// <summary>Where clearbar keeps its files.</summary>
    public static string Folder { get; } = Home();

    private static bool Find()
    {
        int n = 0; GetCurrentPackagePath(ref n, null);
        if (n == 0) return false;
        var path = new StringBuilder(n);
        return GetCurrentPackagePath(ref n, path) == 0 && AppContext.BaseDirectory.StartsWith(path.ToString().TrimEnd('\\') + "\\", StringComparison.OrdinalIgnoreCase);
    }

    private static string Home()
    {
        if (!Is) return AppContext.BaseDirectory;
        var folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "clearbar");
        Directory.CreateDirectory(folder);
        return folder;
    }
}

/// <summary>
/// Has Explorer start a program, as if it had been opened from the desktop. What a Store app starts itself counts as a part of
/// that app: its settings would land in clearbar's private folder, and be gone when clearbar is removed.
/// </summary>
internal static class ByExplorer
{
    [ComImport, Guid("9BA05972-F6A8-11CF-A442-00A0C90A8F39")] private class ShellWindows { }
    [ComImport, Guid("85CB6900-4D95-11CF-960C-0080C7F4EE85"), InterfaceType(ComInterfaceType.InterfaceIsDual)]
    private interface IShellWindows
    {
        void Count(); void Item(); void NewEnum(); void Register(); void RegisterPending(); void Revoke(); void OnNavigate(); void OnActivated();
        [return: MarshalAs(UnmanagedType.IDispatch)] object FindWindowSW(ref object where, ref object root, int kind, out int window, int options);
    }
    [ComImport, Guid("6D5140C1-7436-11CE-8034-00AA006009FA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IServices { [return: MarshalAs(UnmanagedType.IUnknown)] object QueryService(ref Guid service, ref Guid iid); }
    [ComImport, Guid("000214E2-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellBrowser
    {
        void GetWindow(); void ContextSensitiveHelp(); void InsertMenusSB(); void SetMenuSB(); void RemoveMenusSB(); void SetStatusTextSB(); void EnableModelessSB();
        void TranslateAcceleratorSB(); void BrowseObject(); void GetViewStateStream(); void GetControlWindow(); void SendControlMsg();
        IShellView QueryActiveShellView();
    }
    [ComImport, Guid("000214E3-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellView
    {
        void GetWindow(); void ContextSensitiveHelp(); void TranslateAccelerator(); void EnableModeless(); void UIActivate(); void Refresh(); void CreateViewWindow();
        void DestroyViewWindow(); void GetCurrentInfo(); void AddPropertySheetPages(); void SaveViewState(); void SelectItem();
        [return: MarshalAs(UnmanagedType.IDispatch)] object GetItemObject(uint item, ref Guid iid);
    }
    [DllImport("user32")] private static extern bool AllowSetForegroundWindow(uint pid);

    public static void Start(string file, string arguments = "", string verb = "")
    {
        object desktop = 0, none = Type.Missing;
        const int desktopWindow = 8, needObject = 1;
        var services = (IServices)((IShellWindows)new ShellWindows()).FindWindowSW(ref desktop, ref none, desktopWindow, out var window, needObject);
        Guid top = new("4C96BE40-915C-11CF-99D3-00AA004AE837"), browser = typeof(IShellBrowser).GUID, dispatch = new("00020400-0000-0000-C000-000000000046");
        dynamic view = ((IShellBrowser)services.QueryService(ref top, ref browser)).QueryActiveShellView().GetItemObject(0, ref dispatch);
        if (Native.GetWindowThreadProcessId(new IntPtr(window), out var explorer) != 0) AllowSetForegroundWindow(explorer); // so that the new window comes to the front
        view.Application.ShellExecute(file, arguments, "", verb, 1);
    }
}

/// <summary>The Store's way of starting when you sign in: Windows keeps the switch, and shows it in Settings, Startup.</summary>
internal static unsafe class StartupTask
{
    public const string Id = "clearbar"; // as in store\AppxManifest.xml
    public enum State { Off, OffByUser, On, OffByPolicy, OnByPolicy, Unknown }

    [DllImport("combase")] private static extern int RoInitialize(int kind);
    [DllImport("combase", CharSet = CharSet.Unicode)] private static extern int WindowsCreateString(string s, int n, out IntPtr h);
    [DllImport("combase")] private static extern int WindowsDeleteString(IntPtr h);
    [DllImport("combase")] private static extern int RoGetActivationFactory(IntPtr name, ref Guid iid, out IntPtr factory);

    private static Guid _statics = new("EE5B60BD-A148-41A7-B26E-E8B88A1E62F8"), _info = new("00000036-0000-0000-C000-000000000046");
    private static volatile State _now = State.Unknown;
    /// <summary>As last seen. Looks again in the background, as Settings can change it as well.</summary>
    public static State Now { get { Look(); return _now; } }

    public static void Look() => Run(task => { });
    public static void Switch(bool on) => Run(task =>
    {
        if (!on) { Check(((delegate* unmanaged<IntPtr, int>)Slot(task, 7))(task)); return; }
        IntPtr op; Check(((delegate* unmanaged<IntPtr, IntPtr*, int>)Slot(task, 6))(task, &op));
        try { Wait(op); int s; Check(((delegate* unmanaged<IntPtr, int*, int>)Slot(op, 8))(op, &s)); if ((State)s is State.OffByUser or State.OffByPolicy) ByExplorer.Start("ms-settings:startupapps"); } // only the user can switch it on again
        finally { Marshal.Release(op); }
    });

    private static void Run(Action<IntPtr> act)
    {
        var t = new Thread(() =>
        {
            IntPtr name = default, id = default, statics = default, op = default, task = default;
            try
            {
                RoInitialize(1);
                const string type = "Windows.ApplicationModel.StartupTask";
                Check(WindowsCreateString(type, type.Length, out name)); Check(WindowsCreateString(Id, Id.Length, out id));
                Check(RoGetActivationFactory(name, ref _statics, out statics));
                Check(((delegate* unmanaged<IntPtr, IntPtr, IntPtr*, int>)Slot(statics, 7))(statics, id, &op)); Wait(op);
                Check(((delegate* unmanaged<IntPtr, IntPtr*, int>)Slot(op, 8))(op, &task));
                act(task);
                int s; Check(((delegate* unmanaged<IntPtr, int*, int>)Slot(task, 8))(task, &s)); _now = (State)s;
            }
            catch (Exception e) { Log.Write("start with Windows", e); }
            finally { foreach (var p in new[] { task, op, statics }) if (p != default) Marshal.Release(p); WindowsDeleteString(name); WindowsDeleteString(id); }
        }) { IsBackground = true };
        t.Start();
    }

    private static void* Slot(IntPtr o, int i) => (*(void***)o)[i];
    private static void Check(int hr) => Marshal.ThrowExceptionForHR(hr);
    private static void Wait(IntPtr op)
    {
        Check(Marshal.QueryInterface(op, ref _info, out var info));
        try
        {
            for (int i = 0; ; i++)
            {
                int status; Check(((delegate* unmanaged<IntPtr, int*, int>)Slot(info, 7))(info, &status));
                if (status == 1) return;
                if (status != 0 || i > 1500) throw new TimeoutException($"Windows did not answer ({status})");
                Thread.Sleep(20);
            }
        }
        finally { Marshal.Release(info); }
    }
}
