using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;

namespace Clearbar;

/// <summary>One piece of glass: live blur, tint, a sheen from above, a lit edge and a soft shadow.</summary>
public class GlassPanel : ContentControl
{
    public static readonly DependencyProperty RadiusProperty = DependencyProperty.Register(nameof(Radius), typeof(CornerRadius), typeof(GlassPanel), new PropertyMetadata(new CornerRadius(22)));
    public CornerRadius Radius { get => (CornerRadius)GetValue(RadiusProperty); set => SetValue(RadiusProperty, value); }

    /// <summary>It lies against the upper edge of the screen: only its lower corners are round.</summary>
    public bool Hangs { get => _hangs; set { _hangs = value; if (value) BorderThickness = default; } }
    private bool _hangs; private double Round => Math.Max(Radius.TopLeft, Radius.BottomLeft);

    /// <summary>Without a shadow.</summary>
    public bool Flat { get; set; }

    /// <summary>Whether the pack in use decorates this piece.</summary>
    public bool Decorated { get; set; }
    private void Decorate() { if (GetTemplateChild("PART_Decoration") is Ornament o) { o.Hangs = Hangs; o.Radius = Round; o.Pack = Decorated ? Packs.Now : null; } }

    private Border? _fallback; private UIElement? _shadow;
    private LiveGlass? _live; private HwndSource? _source;

    public GlassPanel()
    {
        Focusable = false;
        Loaded += (_, _) => Attach();
        Unloaded += (_, _) => Detach();
        IsVisibleChanged += (_, _) => Update();
        LayoutUpdated += (_, _) => Update();
        SizeChanged += (_, _) => CutShadow();
    }

    public override void OnApplyTemplate() { _fallback = GetTemplateChild("PART_Glass") as Border; _shadow = GetTemplateChild("PART_Shadow") as UIElement; if ((Glass.Light || Flat) && _shadow != null) _shadow.Visibility = Visibility.Collapsed; CutShadow(); Decorate(); }

    private void Attach()
    {
        Detach();
        _source = PresentationSource.FromVisual(this) as HwndSource;
        if (_source == null) return;
        _live = LiveGlass.Create();
        if (_live != null) _source.AddHook(OnHost); else Glass.Changed += Paint;
        Update(); Paint();
        if (Decorated) { Packs.Changed += Decorate; Decorate(); }
    }

    private double _level = 1;
    /// <summary>How much of the whole window shows, when Windows itself fades it (see Stage).</summary>
    internal double Level { set { if (_level == value) return; _level = value; if (_live != null) Update(); } }
    internal double Shown => _level * Opacity;

    private void Detach()
    {
        Glass.Changed -= Paint; Packs.Changed -= Decorate;
        if (_source is { IsDisposed: false }) _source.RemoveHook(OnHost);
        _live?.Dispose(); _live = null; _source = null;
    }

    // Our window moved, or came to the front or went behind something: the glass goes along.
    private IntPtr OnHost(IntPtr h, int msg, IntPtr w, IntPtr l, ref bool handled) { if (msg == 0x47) Update((System.Runtime.InteropServices.Marshal.ReadInt32(l, 2 * IntPtr.Size + 16) & 4) == 0); return IntPtr.Zero; }

    /// <summary>The shadow must not show through the glass, so its middle is cut out.</summary>
    private void CutShadow()
    {
        if (_shadow == null || ActualWidth < 1) return;
        double r = Round, up = Hangs ? r : 0;
        var g = new CombinedGeometry(GeometryCombineMode.Exclude, new RectangleGeometry(new Rect(-80, -80, ActualWidth + 160, ActualHeight + 160)), new RectangleGeometry(new Rect(0, -up, ActualWidth, ActualHeight + up), r, r));
        g.Freeze(); _shadow.Clip = g;
    }

    private Rect _painted;
    /// <summary>Only when it has a new place or size, and not while it moves.</summary>
    private void Paint(bool anyway)
    {
        if (_live != null || _fallback == null || !IsVisible || ActualWidth < 1 || _source is not { IsDisposed: false }) return;
        var place = new Rect(PointToScreen(default), PointToScreen(new Point(ActualWidth, ActualHeight)));
        if (!anyway && place == _painted) return;
        if (Glass.Behind(this) is not { } b) return;
        _painted = place; _fallback.Background = b;
    }
    private void Paint() => Paint(true);

    public void Update() => Update(false);
    private void Update(bool order)
    {
        if (_live == null) { Paint(false); return; }
        if (!IsVisible || ActualWidth < 1 || _source is not { IsDisposed: false }) { _live.Hide(); return; }
        Point a = PointToScreen(default), b = PointToScreen(new Point(ActualWidth, ActualHeight));
        double opacity = _level;
        for (DependencyObject? v = this; v is Visual; v = VisualTreeHelper.GetParent(v)) opacity *= VisualTreeHelper.GetOpacity((Visual)v);
        int x = (int)Math.Round(a.X), y = (int)Math.Round(a.Y), w = (int)Math.Round(b.X) - x, h = (int)Math.Round(b.Y) - y;
        if (w < 1 || h < 1) return;
        _live.Place(_source.Handle, x, y, w, h, (float)(Round * (b.X - a.X) / ActualWidth), (float)opacity, order, Hangs);
    }
}
