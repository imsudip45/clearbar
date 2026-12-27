using System.Runtime.InteropServices;
using System.Text;

namespace Clearbar;

/// <summary>
/// Where this clearbar comes from: the Microsoft Store, its own installer, or a folder it was built in. From a folder, its files
/// stay beside the program. The others keep them in the user's own part of Windows; for the Store, Windows removes them along with the app.
/// </summary>
internal static class Packaged
{
    [DllImport("kernel32", CharSet = CharSet.Unicode)] private static extern int GetCurrentPackagePath(ref int length, StringBuilder? path);

    /// <summary>Compares the folder too: a program started by another Store app can be taken for a part of that one.</summary>
    public static bool Is { get; } = Find();
    /// <summary>Put in place by clearbar-setup.exe.</summary>
    public static bool Installed { get; } = !Is && AppContext.BaseDirectory.TrimEnd('\\').Equals(Installer.Home, StringComparison.OrdinalIgnoreCase);
    public static string InstalledFolder { get; } = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "clearbar");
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
        if (!Is && !Installed) return AppContext.BaseDirectory;
        Directory.CreateDirectory(InstalledFolder);
        return InstalledFolder;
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

    private static volatile State _now = State.Unknown;
    /// <summary>As last seen. Looks again in the background, as Settings can change it as well.</summary>
    public static State Now { get { Look(); return _now; } }

    public static void Look() => Run(_ => { });
    public static void Switch(bool on) => Run(task =>
    {
        if (!on) { WinRt.Check(((delegate* unmanaged<IntPtr, int>)WinRt.Slot(task, 7))(task)); return; }
        IntPtr op; WinRt.Check(((delegate* unmanaged<IntPtr, IntPtr*, int>)WinRt.Slot(task, 6))(task, &op));
        if ((State)WinRt.Number(op) is State.OffByUser or State.OffByPolicy) ByExplorer.Start("ms-settings:startupapps"); // only the user can switch it on again
    });

    private static void Run(Action<IntPtr> act)
    {
        WinRt.Run(() =>
        {
            IntPtr id = WinRt.Text(Id), statics = default, task = default;
            try
            {
                statics = WinRt.Factory("Windows.ApplicationModel.StartupTask", new Guid("EE5B60BD-A148-41A7-B26E-E8B88A1E62F8"));
                IntPtr op; WinRt.Check(((delegate* unmanaged<IntPtr, IntPtr, IntPtr*, int>)WinRt.Slot(statics, 7))(statics, id, &op));
                task = WinRt.Pointer(op);
                act(task);
                int s; WinRt.Check(((delegate* unmanaged<IntPtr, int*, int>)WinRt.Slot(task, 8))(task, &s));
                return (State)s;
            }
            finally { WinRt.Release(task); WinRt.Release(statics); WinRt.Free(id); }
        }).ContinueWith(t => { if (t.IsFaulted) Log.Write("start with Windows", t.Exception!.InnerException!); else _now = t.Result; });
    }
}
