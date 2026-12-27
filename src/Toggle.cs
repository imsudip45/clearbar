using System.Collections.Concurrent;
using System.Windows.Automation;
using System.Windows.Automation.Peers;
using System.Windows.Automation.Provider;
using System.Windows.Controls.Primitives;

namespace Clearbar;

/// <summary>A switch that screen readers can press like the mouse does. WPF's own only changes its look then.</summary>
public class Toggle : ToggleButton
{
    /// <summary>False: a press asks for a change, and the look follows only once Windows has made it.</summary>
    public bool Flips { get; set; } = true;
    protected override void OnToggle() { if (Flips) base.OnToggle(); }

    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);
    private sealed class Peer(Toggle owner) : ToggleButtonAutomationPeer(owner), IToggleProvider
    {
        ToggleState IToggleProvider.ToggleState => owner.IsChecked switch { true => ToggleState.On, false => ToggleState.Off, _ => ToggleState.Indeterminate };
        void IToggleProvider.Toggle() { if (!IsEnabled()) throw new ElementNotEnabledException(); owner.Dispatcher.BeginInvoke(owner.OnClick); }
    }
}

/// <summary>One thread for the older parts of Windows' shell. They get in each other's way when several threads use them.</summary>
internal static class ShellThread
{
    private static readonly BlockingCollection<Action> Work = new();
    static ShellThread()
    {
        var t = new Thread(() => { foreach (var act in Work.GetConsumingEnumerable()) try { act(); } catch (Exception e) { Log.Write("shell", e); } }) { IsBackground = true, Priority = ThreadPriority.BelowNormal, Name = "shell" };
        t.SetApartmentState(ApartmentState.STA); t.Start();
    }
    public static void Run(Action act) => Work.Add(act);
    public static T Get<T>(Func<T> act) { var done = new TaskCompletionSource<T>(); Run(() => { try { done.SetResult(act()); } catch (Exception e) { done.SetException(e); } }); return done.Task.GetAwaiter().GetResult(); }
}
