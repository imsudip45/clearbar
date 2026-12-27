using System.Runtime.InteropServices;

namespace Clearbar;

/// <summary>One notification that Windows is keeping.</summary>
public sealed record Notice(uint Id, string App, string AppId, string Title, string Body, DateTime When);

/// <summary>The notifications of Windows, by the interface Windows has for this. They are shown and never stored or sent.</summary>
internal static unsafe class Notices
{
    [DllImport("combase")] private static extern char* WindowsGetStringRawBuffer(IntPtr s, out int length);
    private const int Allowed = 1, Toast = 1;

    /// <summary>Null when Windows does not let us read them.</summary>
    public static Task<List<Notice>?> Read() => Use(l =>
    {
        var list = new List<Notice>();
        IntPtr op; WinRt.Check(((delegate* unmanaged<IntPtr, int, IntPtr*, int>)WinRt.Slot(l, 10))(l, Toast, &op));
        var all = WinRt.Pointer(op);
        try
        {
            int n; WinRt.Check(((delegate* unmanaged<IntPtr, int*, int>)WinRt.Slot(all, 7))(all, &n));
            for (int i = 0; i < n; i++)
            {
                IntPtr one; if (((delegate* unmanaged<IntPtr, int, IntPtr*, int>)WinRt.Slot(all, 6))(all, i, &one) != 0) continue; // gone in the meantime
                try { if (One(one) is { } notice) list.Add(notice); } finally { WinRt.Release(one); }
            }
        }
        finally { WinRt.Release(all); }
        return list.OrderByDescending(x => x.When).ToList();
    });

    public static Task Dismiss(uint id) => Clear(new[] { id });
    /// <summary>One by one: the function for all of them fails outside of a package.</summary>
    public static Task Clear(IEnumerable<uint> ids) => Use(l => { foreach (var id in ids) _ = ((delegate* unmanaged<IntPtr, uint, int>)WinRt.Slot(l, 13))(l, id); return new(); });

    private static Task<List<Notice>?> Use(Func<IntPtr, List<Notice>> act) => Task.Run(() =>
    {
        IntPtr factory = default, listener = default;
        try
        {
            factory = WinRt.Factory("Windows.UI.Notifications.Management.UserNotificationListener", new Guid("ff6123cf-4386-4aa3-b73d-b804e5b63b23"));
            listener = Get(factory, 6);
            int access; WinRt.Check(((delegate* unmanaged<IntPtr, int*, int>)WinRt.Slot(listener, 7))(listener, &access));
            if (access == 0) access = WinRt.Number(Get(listener, 6)); // not asked yet: Windows asks, for the version from the Store
            return access == Allowed ? act(listener) : null;
        }
        catch (Exception e) { if (!_logged) { _logged = true; Log.Write("notifications", e); } return null; }
        finally { WinRt.Release(listener); WinRt.Release(factory); }
    });
    private static bool _logged; // asked every few seconds: once is enough

    private static IntPtr Get(IntPtr o, int slot) { IntPtr r; WinRt.Check(((delegate* unmanaged<IntPtr, IntPtr*, int>)WinRt.Slot(o, slot))(o, &r)); return r; }
    private static string Text(IntPtr o, int slot)
    {
        IntPtr s; if (((delegate* unmanaged<IntPtr, IntPtr*, int>)WinRt.Slot(o, slot))(o, &s) != 0 || s == IntPtr.Zero) return "";
        try { var p = WindowsGetStringRawBuffer(s, out int n); return new string(p, 0, n).Trim(); } finally { WinRt.Free(s); }
    }

    private static Notice? One(IntPtr u)
    {
        IntPtr app = default, info = default, note = default, visual = default, binding = default, texts = default;
        try
        {
            uint id; WinRt.Check(((delegate* unmanaged<IntPtr, uint*, int>)WinRt.Slot(u, 8))(u, &id));
            long when; WinRt.Check(((delegate* unmanaged<IntPtr, long*, int>)WinRt.Slot(u, 9))(u, &when));
            string name = "", appId = "";
            try { app = Get(u, 7); if (app != IntPtr.Zero) { appId = Text(app, 7); info = Get(app, 8); if (info != IntPtr.Zero) name = Text(info, 6); } } catch (COMException) { /* its program has been removed */ }
            var lines = new List<string>();
            note = Get(u, 6); if (note != IntPtr.Zero) visual = Get(note, 8);
            if (visual != IntPtr.Zero)
            {
                var kind = WinRt.Text("ToastGeneric");
                try { IntPtr b; if (((delegate* unmanaged<IntPtr, IntPtr, IntPtr*, int>)WinRt.Slot(visual, 9))(visual, kind, &b) == 0) binding = b; } finally { WinRt.Free(kind); }
            }
            if (binding != IntPtr.Zero)
            {
                texts = Get(binding, 11); int n; WinRt.Check(((delegate* unmanaged<IntPtr, int*, int>)WinRt.Slot(texts, 7))(texts, &n));
                for (int i = 0; i < Math.Min(n, 6); i++) { IntPtr t; WinRt.Check(((delegate* unmanaged<IntPtr, int, IntPtr*, int>)WinRt.Slot(texts, 6))(texts, i, &t)); try { if (Text(t, 6) is { Length: > 0 } line) lines.Add(line); } finally { WinRt.Release(t); } }
            }
            return new Notice(id, name.Length > 0 ? name : "Windows", appId, lines.FirstOrDefault() ?? name, string.Join("\n", lines.Skip(1)), DateTime.FromFileTimeUtc(when).ToLocalTime());
        }
        catch (COMException) { return null; }
        finally { foreach (var p in new[] { texts, binding, visual, note, info, app }) WinRt.Release(p); }
    }
}
