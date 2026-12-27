using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;

namespace Clearbar;

/// <summary>The dock: icons that grow under the pointer, their names above them, and at the end the downloads and the recycle bin.</summary>
public partial class BarWindow
{
    private const double Slot = 54, IconSize = 48, Most = 1.5, Reach = 135;
    private sealed class Place { public readonly TranslateTransform Move = new(), Jump = new(); public readonly ScaleTransform Grow = new(); public FrameworkElement? Picture; }
    private readonly Dictionary<FrameworkElement, Place> _places = new();
    private double _level, _x, _to; private bool _hot, _runs; private long _last; private FrameworkElement? _over;

    /// <summary>From left to right. The line between is one of them, though it never grows.</summary>
    private List<FrameworkElement> Slots()
    {
        var all = new List<FrameworkElement> { StartSlot };
        for (int i = 0; i < Apps.Items.Count; i++) if (Apps.ItemContainerGenerator.ContainerFromIndex(i) is FrameworkElement e) all.Add(e);
        all.Add(RuleSlot); all.Add(DownloadsSlot); all.Add(BinSlot);
        return all;
    }
    private Place At(FrameworkElement slot)
    {
        if (_places.TryGetValue(slot, out var p) && (p.Picture != null || slot == RuleSlot)) return p;
        if (_places.Count > 80) _places.Clear();
        _places[slot] = p = new Place(); slot.RenderTransform = p.Move; if (slot == RuleSlot) return p;
        var root = slot as Grid ?? (VisualTreeHelper.GetChildrenCount(slot) > 0 ? VisualTreeHelper.GetChild(slot, 0) as Grid : null);
        if (root?.Children.OfType<Button>().FirstOrDefault() is { } b) { p.Picture = b; b.RenderTransformOrigin = new Point(0.5, 1); b.RenderTransform = new TransformGroup { Children = { p.Grow, p.Jump } }; }
        return p;
    }

    private void OnDockMove(object s, MouseEventArgs e) { _to = e.GetPosition(Row).X; if (!_hot && _level < 0.05) _x = _to; _hot = true; Run(); }
    private void OnDockLeave(object s, MouseEventArgs e) { _hot = false; _over = null; Run(); }
    private void OnDockEnter(object s, MouseEventArgs e) => Over((FrameworkElement)s);
    private void Over(FrameworkElement button)
    {
        _over = Slots().FirstOrDefault(s => s.IsAncestorOf(button)); if (_over != null) { NameText.Text = NameOf(_over); Run(); }
    }
    private static string NameOf(FrameworkElement slot) => slot.DataContext is AppItem a ? a.Name : slot.Tag as string ?? "";

    private void Run() { if (_runs) return; _runs = true; _last = System.Diagnostics.Stopwatch.GetTimestamp(); CompositionTarget.Rendering += OnDockFrame; }
    private void OnDockFrame(object? s, EventArgs e)
    {
        double ms = Math.Min(50, System.Diagnostics.Stopwatch.GetElapsedTime(_last).TotalMilliseconds); _last = System.Diagnostics.Stopwatch.GetTimestamp(); if (ms <= 0) return;
        double want = _hot && Theme.Now.Magnify && !_main.AnyUp ? 1 : 0, soft = Motion.On ? Theme.Time : 0.01;
        _level += (want - _level) * (1 - Math.Exp(-ms / (58 * soft))); _x += (_to - _x) * (1 - Math.Exp(-ms / (24 * soft)));
        bool rests = Math.Abs(want - _level) < 0.002 && Math.Abs(_to - _x) < 0.2; if (rests) (_level, _x) = (want, _to);
        Lay();
        double seen = _over != null && !_preview.IsVisible && !_main.AnyUp ? 1 : 0, now = NameTag.Opacity + (seen - NameTag.Opacity) * (1 - Math.Exp(-ms / 45)); NameTag.Opacity = Math.Abs(seen - now) < 0.02 ? seen : now;
        if (rests && NameTag.Opacity == seen) { _runs = false; CompositionTarget.Rendering -= OnDockFrame; }
    }

    /// <summary>Icons near the pointer grow, those beside them make room, and the glass goes along. What lies under the pointer stays there.</summary>
    private void Lay()
    {
        var all = Slots(); var more = new double[all.Count]; var left = new double[all.Count]; double whole = 0, before = 0;
        for (int i = 0; i < all.Count; i++)
        {
            var slot = all[i]; left[i] = slot.TranslatePoint(default, Row).X - At(slot).Move.X; double wide = slot.ActualWidth, far = Math.Abs(left[i] + wide / 2 - _x);
            if (slot != RuleSlot && far < Reach) { double c = Math.Cos(Math.PI / 2 * far / Reach); more[i] = IconSize * (Most - 1) * _level * c * c; }
            whole += more[i]; if (wide > 0) before += more[i] * Math.Clamp((_x - left[i]) / wide, 0, 1);
        }
        double sum = 0;
        for (int i = 0; i < all.Count; i++)
        {
            var p = At(all[i]); p.Move.X = sum + more[i] / 2 - before; p.Grow.ScaleX = p.Grow.ScaleY = 1 + more[i] / IconSize; sum += more[i];
            if (all[i] != _over) continue;
            NameTag.Measure(new Size(400, 100)); double middle = Row.Margin.Left + left[i] + all[i].ActualWidth / 2 + p.Move.X;
            Canvas.SetLeft(NameTag, middle - NameTag.DesiredSize.Width / 2); Canvas.SetTop(NameTag, 54 - IconSize * p.Grow.ScaleY - 9 - NameTag.DesiredSize.Height);
        }
        AppIsland.Margin = new Thickness(-before, 0, before - whole, 0); AppIsland.Update();
    }

    /// <summary>A program that starts or asks for attention hops, for as long as it has reason to.</summary>
    private void Hop(FrameworkElement slot, int times, Func<bool>? still = null)
    {
        if (!Motion.On || times == 0 || still?.Invoke() == false) return;
        var up = new DoubleAnimationUsingKeyFrames { FillBehavior = FillBehavior.Stop };
        up.KeyFrames.Add(new EasingDoubleKeyFrame(-22, TimeSpan.FromMilliseconds(260 * Theme.Time), new QuadraticEase { EasingMode = EasingMode.EaseOut })); up.KeyFrames.Add(new EasingDoubleKeyFrame(0, TimeSpan.FromMilliseconds(520 * Theme.Time), new QuadraticEase { EasingMode = EasingMode.EaseIn }));
        up.Completed += (_, _) => Hop(slot, times - 1, still);
        At(slot).Jump.BeginAnimation(TranslateTransform.YProperty, up);
    }
    private FrameworkElement? SlotOf(AppItem app) => Apps.ItemContainerGenerator.ContainerFromItem(app) as FrameworkElement;

    // ---- downloads and recycle bin ----

    [StructLayout(LayoutKind.Sequential, Pack = 8)] private struct BININFO { public int Size; public long Bytes, Items; }
    [DllImport("shell32", CharSet = CharSet.Unicode)] private static extern int SHQueryRecycleBinW(string? root, ref BININFO info);
    [DllImport("shell32", CharSet = CharSet.Unicode)] private static extern int SHEmptyRecycleBinW(IntPtr owner, string? root, uint flags);
    private const string Bin = "shell:RecycleBinFolder";
    internal static string Downloads => Environment.ExpandEnvironmentVariables(Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders", "{374DE290-123F-4565-9164-39C4925E467B}", null) as string ?? @"%USERPROFILE%\Downloads");

    private bool? _full;
    private async void LookAtBin()
    {
        var full = await Task.Run(() => { var i = new BININFO { Size = Marshal.SizeOf<BININFO>() }; return SHQueryRecycleBinW(null, ref i) == 0 && i.Items > 0; });
        if (full == _full) return;
        _full = full; var picture = await Task.Run(() => ShellThread.Get(() => Icons.Fresh(Bin))); if (picture != null) foreach (var b in All) b.BinIcon.Source = picture;
    }
    private void FillEnds() { DownloadsIcon.Source = ShellThread.Get(() => Icons.Big(Downloads)); BinIcon.Source = _main.BinIcon.Source ?? ShellThread.Get(() => Icons.Big(Bin)); }

    /// <summary>What came last, the newest first.</summary>
    private async void OnDownloads(object s, RoutedEventArgs e)
    {
        Only(null); var folder = Downloads;
        var files = await Task.Run(() => { try { return new DirectoryInfo(folder).EnumerateFileSystemInfos().Where(f => (f.Attributes & (FileAttributes.Hidden | FileAttributes.System)) == 0 && f.Extension.ToLowerInvariant() is not (".tmp" or ".crdownload" or ".part")).OrderByDescending(f => f.LastWriteTime).Take(9).ToList(); } catch (Exception x) when (x is IOException or UnauthorizedAccessException) { return new List<FileSystemInfo>(); } });
        var lines = files.Select(f => new Line(f.Name.Length > 42 ? f.Name[..40].TrimEnd() + "…" : f.Name, f is DirectoryInfo ? "Folder" : "File", () => Shell.Open(f.FullName))).ToList();
        if (lines.Count == 0) lines.Add(new Line("No downloads", "Info")); lines.Add(Line.Rule); lines.Add(new Line("Open Downloads", "Folder", () => Shell.Open(folder))); Menus.Open(lines, DownloadsButton);
    }
    private void OnBin(object s, RoutedEventArgs e) { Only(null); Shell.Open(Bin); }
    private void OnBinMenu(object s, MouseButtonEventArgs e)
    {
        e.Handled = true; Only(null); var lines = new List<Line> { new("Open", "Open", () => Shell.Open(Bin)) };
        if (_main._full == true) lines.Add(new("Empty Recycle Bin", "Bin", () => { var t = new Thread(() => SHEmptyRecycleBinW(IntPtr.Zero, null, 0)); t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); })); // Windows asks first
        Menus.Open(lines, BinButton);
    }
}
