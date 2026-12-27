using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;

namespace Clearbar;

public partial class SearchPanel : PanelWindow
{
    internal Func<IEnumerable<AppItem>> Bar { get; set; } = () => Array.Empty<AppItem>();
    public SearchPanel()
    {
        InitializeComponent();
        SearchIndex.AppsLoaded += () => Dispatcher.BeginInvoke(() => { if (IsVisible) Find(); else Prepare(); }, System.Windows.Threading.DispatcherPriority.ApplicationIdle);
    }

    protected override bool Leans => false;
    protected override Point Place(Rect island) => new(Screen.Left + (Screen.Width - Width) / 2, Screen.Top + Math.Max(10, Screen.Height * 0.17) - Air);
    protected override void Opening() { SearchIndex.LoadApps(); FileIndex.Refresh(); if (Query.Text != Begin) Query.Text = Begin; else Find(); Query.CaretIndex = Begin.Length; Begin = ""; }
    /// <summary>What the next opening starts with.</summary>
    internal string Begin { get; set; } = "";
    protected override void Warm() => Find();
    protected override void Opened() { Query.Focus(); Keyboard.Focus(Query); }

    private void OnType(object sender, TextChangedEventArgs e) => Find();

    private void Find()
    {
        var text = Query.Text; bool any = text.Trim().Length > 0;
        Hint.Visibility = text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        Start.Visibility = any ? Visibility.Collapsed : Visibility.Visible;
        Results.Visibility = any ? Visibility.Visible : Visibility.Collapsed;
        bool ready = FileIndex.Count > 0;
        Speed.Text = ready ? "" : "Preparing search…";
        Foot.Visibility = any || !ready ? Visibility.Visible : Visibility.Collapsed;
        Keys.Text = any ? "↵  Open      Ctrl ↵  Show in folder" : "";
        if (!any)
        {
            var next = SearchIndex.Suggested(Bar(), 12).ToList();
            var now = Suggested.ItemsSource as List<Result>;
            if (now == null || !now.Select(r => (r.Name, r.Target)).SequenceEqual(next.Select(r => (r.Name, r.Target)))) Suggested.ItemsSource = next; // building the icons again would slow the opening
            return;
        }
        var found = SearchIndex.Find(text);
        Results.ItemsSource = found; Results.SelectedIndex = 0;
        Results.ScrollIntoView(found[0]);
    }

    private void OnKey(object sender, KeyEventArgs e)
    {
        int step = e.Key == Key.Down ? 1 : e.Key == Key.Up ? -1 : 0;
        if (step != 0 && Results.IsVisible)
        {
            Results.SelectedIndex = Math.Clamp(Results.SelectedIndex + step, 0, Results.Items.Count - 1);
            Results.ScrollIntoView(Results.SelectedItem);
            e.Handled = true;
        }
        else if (e.Key == Key.Enter)
        {
            var r = Results.IsVisible ? Results.SelectedItem as Result : null;
            if (r is { Kind: Kind.File or Kind.Folder } && Keyboard.Modifiers == ModifierKeys.Control) { Dismiss(false); Shell.Reveal(r.Target); } else Open(r);
            e.Handled = true;
        }
    }

    protected override bool Back() { if (Query.Text.Length == 0) return false; Query.Text = ""; return true; }
    private void OnPick(object sender, MouseButtonEventArgs e) => Open(((ListBoxItem)sender).DataContext as Result);
    private void OnSuggested(object sender, RoutedEventArgs e) => Open(((Button)sender).DataContext as Result);

    private void Open(Result? r)
    {
        if (r == null) return;
        Dismiss(r.Kind == Kind.Sum);
        if (r.Kind == Kind.Sum) { try { Clipboard.SetText(r.Target); } catch { } return; }
        if (r.Kind == Kind.App) Theme.Remember(r.Target);
        Shell.Open(r.Target);
    }
}
