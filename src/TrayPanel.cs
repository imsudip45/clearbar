using System.Windows;
using System.Windows.Controls;

namespace Clearbar;

/// <summary>The tray icons that are not on the bar itself.</summary>
public sealed class TrayPanel : PanelWindow
{
    public TrayPanel()
    {
        Title = "clearbar tray"; Width = 5 * 46 + 20 + 2 * Air; Height = 420;
        var icons = new ItemsControl { Focusable = false, ItemsSource = Tray.InPanel, ItemTemplate = (DataTemplate)Application.Current.FindResource("TrayItem"), ItemsPanel = (ItemsPanelTemplate)Application.Current.FindResource("TrayGrid") };
        var none = new TextBlock { Text = "No icons", Margin = new Thickness(12, 10, 12, 10) };
        none.SetResourceReference(TextBlock.ForegroundProperty, "Quiet");
        Tray.InPanel.CollectionChanged += (_, _) => none.Visibility = Tray.InPanel.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        Content = new GlassPanel { Radius = new CornerRadius(22), Margin = new Thickness(Air), Padding = new Thickness(10), VerticalAlignment = VerticalAlignment.Bottom, Content = new Grid { Children = { icons, none } } };
        AddHandler(System.Windows.Controls.Primitives.ButtonBase.ClickEvent, new RoutedEventHandler((_, _) => { _second.Stop(); if (TrayButton.Stays) return; if (TrayButton.Twice) Dispatcher.BeginInvoke(() => Dismiss(false)); else _second.Start(); }));
        _second.Interval = TimeSpan.FromMilliseconds(TrayButton.GetDoubleClickTime() + 30);
        _second.Tick += (_, _) => { _second.Stop(); Dismiss(false); };
    }

    // After one click the panel stays for as long as a second may follow. A window that opens closes it sooner.
    private readonly System.Windows.Threading.DispatcherTimer _second = new();
    protected override void Opening() => _second.Stop();

    protected override Point Place(Rect island)
    {
        var p = base.Place(island);
        return new Point(Math.Min(p.X, SystemParameters.PrimaryScreenWidth - Width + Air - 16), p.Y);
    }
}
