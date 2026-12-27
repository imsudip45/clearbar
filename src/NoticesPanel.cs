using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>The notifications, by program. A click opens the program; the cross takes one away.</summary>
public sealed class NoticesPanel : PanelWindow
{
    private readonly StackPanel _list = new();
    private readonly ScrollViewer _scroll;
    private readonly Button _clear;
    private readonly DispatcherTimer _look = new() { Interval = TimeSpan.FromSeconds(5) };
    private List<Notice>? _now = new(); private HashSet<uint> _seen = new(); private bool _asked, _busy, _sample; private int _moving;

    /// <summary>Whether there is something that has not been looked at.</summary>
    public bool Unread => _now?.Any(n => !_seen.Contains(n.Id)) == true;
    public event Action? Changed;

    public NoticesPanel()
    {
        Title = "clearbar notifications"; Width = 436; Height = 680;
        _clear = new Button { Style = Of("Press"), Height = 34, Padding = new Thickness(14, 0, 14, 0), Background = Paint("Tile"), Content = new TextBlock { Text = "Clear all", FontSize = 13 } };
        AutomationProperties.SetName(_clear, "Clear all"); _clear.Click += (_, _) => Clear();
        DockPanel.SetDock(_clear, Dock.Right);
        var head = new DockPanel { Margin = new Thickness(4, 0, 0, 12), Children = { _clear, new TextBlock { Text = "Notifications", FontSize = 18, FontWeight = FontWeights.SemiBold, VerticalAlignment = VerticalAlignment.Center } } };
        _scroll = new ScrollViewer { Content = _list, MaxHeight = 530, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Focusable = false, Margin = new Thickness(0, 0, -10, 0) };
        Content = new GlassPanel { Radius = new CornerRadius(26), Margin = new Thickness(Air), Padding = new Thickness(18), VerticalAlignment = VerticalAlignment.Bottom, Content = new StackPanel { Children = { head, _scroll } } };
        _look.Tick += async (_, _) => { if (IsUp || !Ornament.Quiet) await Look(); };
    }

    private static Style Of(string key) => (Style)Application.Current.FindResource(key);
    private static Brush Paint(string key) => (Brush)Application.Current.FindResource(key);

    public async void Watch() { _look.Start(); await Look(); }
    protected override void OnClosed(EventArgs e) { _look.Stop(); base.OnClosed(e); }

    private async Task Look()
    {
        if (_busy || _sample || _moving > 0) return;
        _busy = true;
        try
        {
            var next = await Notices.Read(); if (_moving > 0) return; // what is being taken away would come back
            bool same = _asked && (next == null ? _now == null : _now != null && next.SequenceEqual(_now));
            _asked = true; _now = next;
            if (IsUp) See();
            if (!same) { if (IsUp) Renew(); else Fill(); Changed?.Invoke(); }
        }
        finally { _busy = false; }
    }
    private void See() { if (_now != null) _seen = _now.Select(n => n.Id).ToHashSet(); }

    protected override Point Place(Rect island) => new(island.Right - Width + Air, island.Top - 12 + Air - Height);
    protected override void Warm() => Fill();
    protected override void Opening() { _scroll.ScrollToTop(); See(); Fill(); Changed?.Invoke(); _ = Look(); }

    internal void Sample()
    {
        _sample = true; var n = DateTime.Now;
        _now = new() { new(1, "Mail", "", "Lunch on Friday?", "The new place by the river has a table at one.", n.AddMinutes(-4)), new(2, "Mail", "", "Your tickets", "Two seats, row F. See you there!", n.AddMinutes(-50)), new(3, "Calendar", "", "Design review", "Starts in 15 minutes", n.AddMinutes(-12)) };
        Fill();
    }

    // ---- how they go ----

    /// <summary>The cards glide away one after the other, then the panel closes up around what is left.</summary>
    private async void Clear()
    {
        if (_moving > 0 || _now is not { Count: > 0 } all) return;
        _moving++;
        try
        {
            var gone = _sample ? Task.CompletedTask : Notices.Clear(all.Select(n => n.Id).ToList()); _now = new(); Changed?.Invoke();
            if (IsUp && Motion.On)
            {
                const int each = 45, one = 240; int n = 0;
                foreach (FrameworkElement e in _list.Children)
                {
                    double y = e.TranslatePoint(new Point(), _scroll).Y; if (y + e.ActualHeight < 0 || y > _scroll.ActualHeight) continue; // out of sight anyway
                    Motion.Off(e, 44, one, each * n++);
                }
                Motion.Off(_clear, 0, one, 0);
                await Task.Delay((int)((one + each * Math.Max(0, n - 1) - 50) * Theme.Time));
            }
            Renew(); await gone;
        }
        finally { _moving--; }
        await Look();
    }

    /// <summary>One card glides away and those below move up.</summary>
    private async void Remove(Notice n, FrameworkElement card)
    {
        if (_now is not { Count: > 1 }) { Clear(); return; }
        if (!_now.Remove(n)) return;
        _moving++;
        try
        {
            var gone = _sample ? Task.CompletedTask : Notices.Dismiss(n.Id); Changed?.Invoke(); int at = _list.Children.IndexOf(card);
            if (IsUp && Motion.On && at > 0)
            {
                var going = new List<FrameworkElement> { card }; if (_now.All(o => o.App != n.App)) going.Add((FrameworkElement)_list.Children[at - 1]); // and the name of its program
                foreach (var e in going) { e.IsHitTestVisible = false; Motion.Off(e, 44, 220, 0); }
                await Task.Delay((int)(150 * Theme.Time));
                await Task.WhenAll(going.Select(e => { e.BeginAnimation(MarginProperty, new System.Windows.Media.Animation.ThicknessAnimation(new Thickness(e.Margin.Left, 0, e.Margin.Right, 0), TimeSpan.FromMilliseconds(230 * Theme.Time))); return Motion.Height(e, e.ActualHeight, 0, 230, false); }));
            }
            await gone;
        }
        finally { _moving--; }
        if (_moving == 0) { Fill(); await Look(); }
    }

    /// <summary>Fills the list anew; the panel grows or shrinks to it.</summary>
    private void Renew()
    {
        double from = _scroll.ActualHeight; Fill();
        if (!IsUp || !Motion.On || from < 1) return;
        _list.Measure(new Size(_scroll.ActualWidth, double.PositiveInfinity)); double to = Math.Min(_scroll.MaxHeight, _list.DesiredSize.Height);
        if (Math.Abs(to - from) > 1) _ = Motion.Height(_scroll, from, to, 360, true);
        if (_now is not { Count: > 0 }) Motion.In(_list, 0, 10, 380);
    }

    private void Fill()
    {
        _scroll.BeginAnimation(HeightProperty, null); _clear.BeginAnimation(OpacityProperty, null);
        _list.Children.Clear();
        _clear.Visibility = _now is { Count: > 0 } ? Visibility.Visible : Visibility.Collapsed;
        if (_now is not { Count: > 0 })
        {
            var text = new TextBlock { Text = _now == null ? "clearbar does not have permission to show notifications." : "No new notifications", Foreground = Paint("Quiet"), TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center, Margin = new Thickness(10, 26, 20, 30) };
            _list.Children.Add(text);
            if (_now != null) return;
            var allow = new Button { Style = Of("Press"), Height = 40, Margin = new Thickness(0, 0, 10, 0), Background = Paint("Tile"), Content = new TextBlock { Text = "Open settings" } };
            allow.Click += (_, _) => { Dismiss(false); Shell.Open("ms-settings:privacy-notifications"); }; _list.Children.Add(allow); // only Windows' own page can
            return;
        }
        foreach (var app in _now.GroupBy(n => n.App))
        {
            var picture = Known(app.First()) ? Icons.Get(Target(app.First())) : null;
            FrameworkElement icon = picture != null ? new Image { Source = picture, Width = 18, Height = 18 } : new Viewbox { Width = 16, Child = new System.Windows.Shapes.Path { Data = Glyphs.Get("Bell"), Style = Of("Line") } };
            icon.Margin = new Thickness(0, 0, 9, 0);
            _list.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(6, _list.Children.Count == 0 ? 0 : 10, 0, 7), Children = { icon, new TextBlock { Text = app.Key, Style = Of("Heading"), VerticalAlignment = VerticalAlignment.Center } } });
            foreach (var n in app) _list.Children.Add(Card(n));
        }
    }

    private static string Target(Notice n) => "shell:AppsFolder\\" + n.AppId;
    private static bool Known(Notice n) => n.AppId.Length > 0 && Icons.Get(Target(n)) != null;

    private Border Card(Notice n)
    {
        Border? card = null;
        var close = new Button { Style = Of("Press"), Width = 28, Height = 28, Margin = new Thickness(6, -3, -5, 0), VerticalAlignment = VerticalAlignment.Top, Opacity = 0, Content = new Viewbox { Width = 11, Child = new System.Windows.Shapes.Path { Data = Glyphs.Get("Close"), Style = Of("Line") } } };
        AutomationProperties.SetName(close, "Dismiss " + n.Title); DockPanel.SetDock(close, Dock.Right);
        close.Click += (_, e) => { e.Handled = true; if (card != null) Remove(n, card); };
        var when = new TextBlock { Text = Ago(n.When), FontSize = 12, Foreground = Paint("Quiet"), Margin = new Thickness(10, 1, 0, 0) }; DockPanel.SetDock(when, Dock.Right);
        var words = new StackPanel { Children = { new DockPanel { Children = { when, new TextBlock { Text = n.Title, FontWeight = FontWeights.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis } } } } };
        if (n.Body.Length > 0) words.Children.Add(new TextBlock { Text = n.Body, FontSize = 13, LineHeight = 18, MaxHeight = 72, Foreground = Paint("Quiet"), TextWrapping = TextWrapping.Wrap, TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(0, 3, 0, 0) });
        card = new Border { CornerRadius = new CornerRadius(16), Background = Paint("Tile"), Padding = new Thickness(14, 11, 12, 12), Margin = new Thickness(0, 0, 10, 6), Cursor = Known(n) ? Cursors.Hand : null, Child = new DockPanel { Children = { close, words } } };
        AutomationProperties.SetName(card, n.Title);
        card.MouseEnter += (_, _) => { card.Background = Paint("Hover"); close.Opacity = 1; }; card.MouseLeave += (_, _) => { card.Background = Paint("Tile"); close.Opacity = 0; };
        card.MouseLeftButtonUp += async (_, _) => { if (!Known(n)) return; Dismiss(false); Shell.Open(Target(n)); _now?.Remove(n); Changed?.Invoke(); if (!_sample) await Notices.Dismiss(n.Id); }; // the panel is closing: nothing in it moves
        return card;
    }

    private static string Ago(DateTime t)
    {
        var d = DateTime.Now - t;
        return d.TotalMinutes < 1 ? "now" : d.TotalMinutes < 60 ? $"{(int)d.TotalMinutes} min" : t.Date == DateTime.Today ? t.ToString("t") : d.TotalDays < 6 ? t.ToString("dddd") : t.ToString("d MMM");
    }
}
