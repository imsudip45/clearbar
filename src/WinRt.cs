using System.Runtime.InteropServices;

namespace Clearbar;

/// <summary>Just enough to call the newer parts of Windows (WinRT) without a package. On a thread of its own, see <see cref="Run"/>.</summary>
internal static unsafe class WinRt
{
    [DllImport("combase")] private static extern int RoInitialize(int kind);
    [DllImport("combase", CharSet = CharSet.Unicode)] private static extern int WindowsCreateString(string s, int n, out IntPtr h);
    [DllImport("combase")] private static extern int WindowsDeleteString(IntPtr h);
    [DllImport("combase")] private static extern int RoGetActivationFactory(IntPtr name, ref Guid iid, out IntPtr factory);
    private static Guid _info = new("00000036-0000-0000-C000-000000000046");

    /// <summary>The numbers of the functions every such object has: three of COM, three of WinRT.</summary>
    public const int First = 6;
    public static void* Slot(IntPtr o, int i) => (*(void***)o)[i];
    public static void Check(int hr) => Marshal.ThrowExceptionForHR(hr);
    public static void Release(IntPtr p) { if (p != IntPtr.Zero) Marshal.Release(p); }

    public static Task<T> Run<T>(Func<T> act)
    {
        var done = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        new Thread(() => { try { RoInitialize(1); done.SetResult(act()); } catch (Exception e) { done.SetException(e); } }) { IsBackground = true, Name = "winrt" }.Start();
        return done.Task;
    }

    public static IntPtr Text(string s) { Check(WindowsCreateString(s, s.Length, out var h)); return h; }
    public static void Free(IntPtr text) => WindowsDeleteString(text);

    public static IntPtr Factory(string type, Guid iid)
    {
        var name = Text(type);
        try { Check(RoGetActivationFactory(name, ref iid, out var f)); return f; } finally { Free(name); }
    }

    /// <summary>Waits for an operation, hands out its result and lets go of it.</summary>
    public static IntPtr Pointer(IntPtr op) { try { Wait(op); IntPtr r; Check(((delegate* unmanaged<IntPtr, IntPtr*, int>)Slot(op, 8))(op, &r)); return r; } finally { Release(op); } }
    public static int Number(IntPtr op) { try { Wait(op); int r; Check(((delegate* unmanaged<IntPtr, int*, int>)Slot(op, 8))(op, &r)); return r; } finally { Release(op); } }

    private static void Wait(IntPtr op)
    {
        Check(Marshal.QueryInterface(op, in _info, out var info));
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
        finally { Release(info); }
    }
}

/// <summary>The switches of Wi-Fi and Bluetooth, the same ones as in Windows' own quick settings.</summary>
internal static unsafe class Radios
{
    public const int Wifi = 1, Bluetooth = 3;

    /// <summary>True or false for on and off; null when there is no such radio, or it is switched off in hardware.</summary>
    public static Task<bool?> Read(int kind) => Ask(kind, r => { int s; WinRt.Check(((delegate* unmanaged<IntPtr, int*, int>)WinRt.Slot(r, 9))(r, &s)); return s switch { 1 => true, 2 => false, _ => null }; });

    public static Task<bool?> Set(int kind, bool on) => Ask(kind, r =>
    {
        IntPtr op; WinRt.Check(((delegate* unmanaged<IntPtr, int, IntPtr*, int>)WinRt.Slot(r, 6))(r, on ? 1 : 2, &op));
        const int allowed = 1;
        return WinRt.Number(op) == allowed ? on : null;
    });

    private static Task<bool?> Ask(int kind, Func<IntPtr, bool?> act)
    {
        return WinRt.Run(() =>
        {
            IntPtr factory = default, all = default;
            try
            {
                factory = WinRt.Factory("Windows.Devices.Radios.Radio", new Guid("5FB6A12E-67CB-46AE-AAE9-65919F86EFF4"));
                IntPtr op; WinRt.Check(((delegate* unmanaged<IntPtr, IntPtr*, int>)WinRt.Slot(factory, WinRt.First))(factory, &op));
                all = WinRt.Pointer(op);
                int n; WinRt.Check(((delegate* unmanaged<IntPtr, int*, int>)WinRt.Slot(all, 7))(all, &n));
                for (int i = 0; i < n; i++)
                {
                    IntPtr radio; WinRt.Check(((delegate* unmanaged<IntPtr, int, IntPtr*, int>)WinRt.Slot(all, 6))(all, i, &radio));
                    try { int k; WinRt.Check(((delegate* unmanaged<IntPtr, int*, int>)WinRt.Slot(radio, 11))(radio, &k)); if (k == kind) return act(radio); }
                    finally { WinRt.Release(radio); }
                }
                return null;
            }
            finally { WinRt.Release(all); WinRt.Release(factory); }
        }).ContinueWith(t => { if (t.IsFaulted) Log.Write("radio", t.Exception!.InnerException!); return t.IsFaulted ? null : t.Result; });
    }
}
