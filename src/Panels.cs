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
        Deactivated += (_, _) => { if (Environment.TickCount64 < _held) return; if (IsUp) _left = Environment.TickCount64; Dismiss(false); };
        PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) { if (!Back()) Dismiss(true); e.Handled = true; } };
    }

    protected virtual Point Place(Rect island) => new(island.Left + (island.Width - Width) / 2, island.Top - 12 + Air - Height);
    /// <summary>The screen it opens on, in the same units as the island.</summary>
    protected Rect Screen { get; private set; }
    private Native.RECT _screen;
    protected virtual void Opening() { }
    protected virtual void Opened() { }
    /// <summary>Fills the panel ahead of time.</summary>
    protected virtual void Warm() => Opening();
    /// <summary>One step back inside the panel. False when there is none.</summary>
    protected virtual bool Back() => false;

    /// <summary>Whether a panel that is shorter than its window lies at the side of its button. One with a place of its own does not.</summary>
    protected virtual bool Leans => true;
    /// <summary>Stays open through a change it made itself, during which other windows come and go.</summary>
    public async void Hold(int milliseconds) { _held = Environment.TickCount64 + milliseconds; await Task.Delay(milliseconds); if (IsUp && !IsActive) Activate(); }
    private long _held;
    private bool _below;
    /// <summary>The place it takes at the top of the screen, while it is open there.</summary>
    internal Rect? Hangs => _below && IsUp ? new Rect(Left + Air, Top + Air, Width - 2 * Air, Height - 2 * Air) : null;
    /// <summary>Right below the button that was pressed, as far as the edges of the screen allow.</summary>
    private Point PlaceBelow(Rect island)
    {
        double x = island.Left + (island.Width - Width) / 2;
        return new(Math.Clamp(x, Screen.Left + 12 - Air, Math.Max(Screen.Left + 12 - Air, Screen.Right - 12 + Air - Width)), island.Bottom + 8 - Air);
    }

    private Stage? _stage;
    private bool _closing;
    private long _left;
    private static IntPtr _before; // shared: one panel can lead to the next, such as Start to the search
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

    public void Toggle(Spot spot)
    {
        bool elsewhere = !Screens.Same(spot.Screen, _screen);
        if (IsUp && !elsewhere) { Dismiss(true); return; }
        if (!elsewhere && _closing && Environment.TickCount64 - _left < 300) return; // this very click has just closed it
        if (elsewhere) _stage?.Blank(); // it was open on another screen
        bool again = _closing && !elsewhere; _closing = false; _screen = spot.Screen;
        ShowActivated = true;
        var front = Native.GetForegroundWindow(); if (System.Windows.Interop.HwndSource.FromHwnd(front) == null) _before = front;
        if (!again) Screens.Bring(this, spot.Screen);
        Opening();
        var dpi = VisualTreeHelper.GetDpi(this); var s = spot.Screen;
        Screen = new Rect(s.Left / dpi.DpiScaleX, s.Top / dpi.DpiScaleY, s.Width / dpi.DpiScaleX, s.Height / dpi.DpiScaleY);
        _below = spot.Below; if (Leans && Content is GlassPanel { VerticalAlignment: VerticalAlignment.Top or VerticalAlignment.Bottom } g) g.VerticalAlignment = _below ? VerticalAlignment.Top : VerticalAlignment.Bottom;
        var p = _below ? PlaceBelow(spot.Island) : Place(spot.Island); Left = p.X; Top = p.Y;
        Show();
        _stage ??= new Stage(this, (GlassPanel)Content);
        _stage.At(p.X * dpi.DpiScaleX, p.Y * dpi.DpiScaleY);
        Activate();
        Opened();
        // Once it has been drawn; it moves as a finished picture.
        Dispatcher.BeginInvoke(() => { if (IsUp) _stage.In(0, (_below ? -16 : 16) * dpi.DpiScaleY, again); }, System.Windows.Threading.DispatcherPriority.Input);
    }

    /// <summary>Fades away. With <paramref name="back"/>, the window in use before gets the keyboard at once, not after the fade.</summary>
    public void Dismiss(bool back)
    {
        if (!IsVisible || _closing) return;
        if (Left < -10000 || _stage == null) { Hide(); return; }
        _closing = true;
        if (back && IsActive && _before != IntPtr.Zero) Native.SetForegroundWindow(_before);
        _stage.Out((_below ? -8 : 8) * VisualTreeHelper.GetDpi(this).DpiScaleY, () => { if (!_closing) return; _closing = false; Hide(); });
    }
}
