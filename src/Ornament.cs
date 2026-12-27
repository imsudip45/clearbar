using System.Windows;
using System.Windows.Media;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>
/// Draws what a pack brings: a string of lights and things that fall or rise. Every piece is drawn once; only its place or
/// brightness changes, 25 times a second at most. It stands still where that would cost or disturb (see <see cref="Quiet"/>).
/// </summary>
public sealed class Ornament : FrameworkElement
{
    private readonly VisualCollection _pieces;
    private Pack? _pack; private bool _moves = true; private Size _drawn;
    private static bool _quiet;
    private static event Action? QuietChanged;

    /// <summary>True while a program fills the screen, the battery is being saved, or nobody has touched the computer for a while.</summary>
    public static bool Quiet { get => _quiet; set { if (_quiet == value) return; _quiet = value; QuietChanged?.Invoke(); } }

    public Ornament()
    {
        _pieces = new VisualCollection(this); IsHitTestVisible = false; Focusable = false;
        Loaded += (_, _) => { QuietChanged += Draw; Draw(); }; Unloaded += (_, _) => { QuietChanged -= Draw; _pieces.Clear(); _steps.Clear(); Join(); }; IsVisibleChanged += (_, _) => Join();
        SizeChanged += (_, _) => { if (Math.Abs(_drawn.Width - ActualWidth) > 24 || Math.Abs(_drawn.Height - ActualHeight) > 2) Draw(); else Cut(); };
    }

    public Pack? Pack { get => _pack; set { if (_pack == value) return; _pack = value; Draw(); } }
    public bool Moves { get => _moves; set { if (_moves == value) return; _moves = value; Draw(); } }
    public double Radius { get; set; } = 21;
    public bool Hangs { get; set; }

    protected override int VisualChildrenCount => _pieces.Count;
    protected override Visual GetVisualChild(int i) => _pieces[i];
    protected override Size MeasureOverride(Size available) => default;

    private void Cut() { if (ActualWidth < 2) return; var r = new RectangleGeometry(new Rect(0, Hangs ? -Radius : 0, ActualWidth, ActualHeight + (Hangs ? Radius : 0)), Radius, Radius); r.Freeze(); Clip = r; }

    private void Draw()
    {
        _pieces.Clear(); _steps.Clear();
        double w = ActualWidth, h = ActualHeight;
        if (_pack == null || w < 20 || h < 10 || !IsLoaded) { Join(); return; }
        _drawn = new Size(w, h); Cut();
        bool moves = _moves && !_quiet && Motion.On && !Glass.Light;
        var random = new Random(_pack.Id.Length * 7 + (int)w);
        if (_pack.Fall is { } f) Fall(f, w, h, moves, random);
        if (_pack.Lights.Length > 0) Lights(_pack.Lights, w, h, moves);
        Join();
    }

    private static Color Colour(string s) => (Color)ColorConverter.ConvertFromString(s);

    // One clock for all of them, so that everything on every screen is drawn together, and nothing at all for what nobody sees.
    private static readonly DispatcherTimer Clock = new(DispatcherPriority.Render) { Interval = TimeSpan.FromMilliseconds(40) };
    private static readonly HashSet<Ornament> Seen = new();
    private readonly List<Action<double>> _steps = new();
    static Ornament() => Clock.Tick += (_, _) => { double t = System.Diagnostics.Stopwatch.GetTimestamp() / (double)System.Diagnostics.Stopwatch.Frequency; foreach (var o in Seen) foreach (var step in o._steps) step(t); };
    private void Join() { if (_steps.Count > 0 && IsVisible) Seen.Add(this); else Seen.Remove(this); if (Seen.Count > 0) Clock.Start(); else Clock.Stop(); }
    /// <summary>From 0 to 1 and on again from 0.</summary>
    private static double Round(double t, double seconds) { double x = t / seconds; return x - Math.Floor(x); }
    /// <summary>From 0 to 1 and back, softly.</summary>
    private static double Wave(double t, double seconds) => 0.5 - 0.5 * Math.Cos(Math.PI * t / seconds);

    private const double Slim = 40; // the line at the top

    private void Fall(Falling f, double w, double h, bool moves, Random random)
    {
        bool slim = h < Slim;
        int n = Math.Clamp((int)Math.Round(f.Count * w / 300), 3, slim ? 32 : 24);
        var shape = Shapes.Get(f.Shape);
        for (int i = 0; i < n; i++)
        {
            double size = (f.Size[0] + random.NextDouble() * (f.Size[1] - f.Size[0])) * (slim ? 0.8 : 1), x = (i + random.NextDouble()) * w / n, y = random.NextDouble() * h;
            var brush = new SolidColorBrush(Colour(f.Colours[i % f.Colours.Length])) { Opacity = 0.45 + random.NextDouble() * 0.4 };
            var place = new TranslateTransform(x, y); var turn = new RotateTransform(f.Spin ? random.NextDouble() * 360 : 0);
            var piece = new DrawingVisual { Transform = new TransformGroup { Children = { new TranslateTransform(-12, -12), new ScaleTransform(size / 24, size / 24), turn, place } } };
            using (var d = piece.RenderOpen()) d.DrawGeometry(brush, null, shape);
            _pieces.Add(piece);
            if (!moves) continue;
            if (f.Seconds == 0) // twinkle
            {
                double time = 1.6 + random.NextDouble() * 2.6, ahead = random.NextDouble() * time * 2;
                _steps.Add(t => brush.Opacity = 0.12 + 0.78 * Wave(t + ahead, time));
                continue;
            }
            double seconds = f.Seconds * (0.75 + random.NextDouble() * 0.6), from = f.Rise ? h + size : -size, to = f.Rise ? -size : h + size;
            double off = random.NextDouble() * seconds, angle = turn.Angle, way = i % 2 == 0 ? 360 : -360, sway = f.Sway; bool spins = f.Spin;
            _steps.Add(t =>
            {
                place.Y = from + (to - from) * Round(t + off, seconds);
                if (sway > 0) place.X = x + sway * (Wave(t + off, seconds / 3) - 0.5);
                if (spins) turn.Angle = angle + way * Round(t, seconds * 1.3);
            });
        }
    }

    /// <summary>A wire along the upper edge, hanging a little between the lights. In the line at the top it runs along the lower edge, clear of the words.</summary>
    private void Lights(string[] colours, double w, double h, bool moves)
    {
        double step = h < Slim ? 34 : 26, sag = h < Slim ? 2.5 : 4, up = h < Slim ? h - 8 : 1, glows = h < Slim ? 5 : 7; double left = Radius * 0.75, width = w - 2 * left; int n = Math.Max(2, (int)(width / step)); double gap = width / n;
        var wire = new StreamGeometry();
        using (var g = wire.Open()) { g.BeginFigure(new Point(left, up), false, false); for (int i = 0; i < n; i++) g.QuadraticBezierTo(new Point(left + (i + 0.5) * gap, up + 2 * sag), new Point(left + (i + 1) * gap, up), true, true); }
        wire.Freeze();
        var line = new DrawingVisual(); using (var d = line.RenderOpen()) d.DrawGeometry(null, new Pen(new SolidColorBrush(Color.FromArgb(0x66, 0xFF, 0xFF, 0xFF)), 0.8), wire);
        _pieces.Add(line);
        for (int c = 0; c < colours.Length; c++)
        {
            var colour = Colour(colours[c]); var glow = new RadialGradientBrush(Color.FromArgb(0x90, colour.R, colour.G, colour.B), Color.FromArgb(0, colour.R, colour.G, colour.B)); var lamp = new SolidColorBrush(colour);
            var group = new DrawingVisual();
            using (var d = group.RenderOpen())
                for (int i = c; i < n; i += colours.Length) { var p = new Point(left + (i + 0.5) * gap, up + sag + 2); d.DrawEllipse(glow, null, p, glows, glows); d.DrawEllipse(lamp, null, p, 2.1, 2.6); }
            _pieces.Add(group);
            if (!moves) continue;
            double phase = 2.6 * c / colours.Length;
            _steps.Add(t => { double on = Wave(t + phase, 1.3); glow.Opacity = 0.15 + 0.85 * on; lamp.Opacity = 0.45 + 0.55 * on; });
        }
    }
}
