using System.Windows;
using System.Windows.Input;
using System.Windows.Media;

namespace Clearbar;

/// <summary>A panel that rises into place and goes away when you click elsewhere or press Escape.</summary>
public abstract class PanelWindow : Window
{
    protected const double Air = 28; // room for the shadow
    protected PanelWindow()
    {
        Direct.Make(this, () => (FrameworkElement)Content, () => Dismiss(false)); ShowInTaskbar = false; Topmost = true;
        WindowStartupLocation = WindowStartupLocation.Manual; UseLayoutRounding = true;
        SetResourceReference(FontFamilyProperty, "Text"); FontSize = 14;
        Deactivated += (_, _) => { if (IsUp) _left = Environment.TickCount64; Dismiss(false); };
        PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) { if (!Back()) Dismiss(true); e.Handled = true; } };
    }

    protected virtual Point Place(Rect island) => new(island.Left + (island.Width - Width) / 2, island.Top - 12 + Air - Height);
    protected virtual void Opening() { }
    protected virtual void Opened() { }
    /// <summary>Fills the panel ahead of time.</summary>
    protected virtual void Warm() => Opening();
    /// <summary>One step back inside the panel. False when there is none.</summary>
    protected virtual bool Back() => false;

    private Stage? _stage;
    private bool _closing;
    private long _left;
    private IntPtr _before;
    /// <summary>Whether it is open and staying so.</summary>
    public bool IsUp => IsVisible && !_closing && Left > -10000;

    /// <summary>Lets Windows make everything ready out of sight, so that the first opening is as quick as the rest.</summary>
    public void Prepare()
    {
        if (IsVisible) return;
        ShowActivated = false; Left = -20000; Top = -20000;
        Warm();
        Show();
        UpdateLayout();
        _stage ??= new Stage(this, (GlassPanel)Content);
        Dispatcher.BeginInvoke(() => { if (Left < -10000) Hide(); }, System.Windows.Threading.DispatcherPriority.ApplicationIdle);
    }

    public void Toggle(Rect island)
    {
        if (IsUp) { Dismiss(true); return; }
        if (_closing && Environment.TickCount64 - _left < 300) return; // this very click has just closed it
        bool again = _closing; _closing = false;
        ShowActivated = true;
        if (!again) _before = Native.GetForegroundWindow();
        Opening();
        var p = Place(island); Left = p.X; Top = p.Y;
        var dpi = VisualTreeHelper.GetDpi(this);
        Show();
        _stage ??= new Stage(this, (GlassPanel)Content);
        _stage.At(p.X * dpi.DpiScaleX, p.Y * dpi.DpiScaleY);
        Activate();
        Opened();
        // Once it has been drawn; it moves as a finished picture.
        Dispatcher.BeginInvoke(() => { if (IsUp) _stage.In(0, 16 * dpi.DpiScaleY, again); }, System.Windows.Threading.DispatcherPriority.Input);
    }

    /// <summary>Fades away. With <paramref name="back"/>, the window in use before gets the keyboard at once, not after the fade.</summary>
    public void Dismiss(bool back)
    {
        if (!IsVisible || _closing) return;
        if (Left < -10000 || _stage == null) { Hide(); return; }
        _closing = true;
        if (back && IsActive && _before != IntPtr.Zero) Native.SetForegroundWindow(_before);
        _stage.Out(8 * VisualTreeHelper.GetDpi(this).DpiScaleY, () => { if (!_closing) return; _closing = false; Hide(); });
    }
}
