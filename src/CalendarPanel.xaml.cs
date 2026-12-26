using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Clearbar;

public partial class CalendarPanel : PanelWindow
{
    private DateTime _month;
    public CalendarPanel() => InitializeComponent();

    protected override Point Place(Rect island) => new(island.Left - Air, island.Top - 12 + Air - Height);
    protected override void Opening()
    {
        var now = DateTime.Now;
        Today.Text = now.ToString("dddd, d MMMM yyyy"); Now.Text = now.ToString("t");
        _month = new DateTime(now.Year, now.Month, 1); Draw();
    }
    private void OnNext(object s, RoutedEventArgs e) { _month = _month.AddMonths(1); Draw(); Motion.In(Days, 18, 0, 220); }
    private void OnPrevious(object s, RoutedEventArgs e) { _month = _month.AddMonths(-1); Draw(); Motion.In(Days, -18, 0, 220); }

    private void Draw()
    {
        var f = CultureInfo.CurrentCulture.DateTimeFormat; int first = (int)f.FirstDayOfWeek;
        Month.Text = _month.ToString("MMMM yyyy");
        Names.Children.Clear(); Days.Children.Clear();
        for (int i = 0; i < 7; i++) Names.Children.Add(new TextBlock { Text = f.AbbreviatedDayNames[(first + i) % 7][..Math.Min(2, f.AbbreviatedDayNames[(first + i) % 7].Length)], Style = (Style)FindResource("Heading"), HorizontalAlignment = HorizontalAlignment.Center });
        var day = _month.AddDays(-(((int)_month.DayOfWeek - first + 7) % 7));
        for (int i = 0; i < 42; i++, day = day.AddDays(1))
        {
            bool today = day.Date == DateTime.Today;
            var cell = new Border { Width = 36, Height = 36, CornerRadius = new CornerRadius(18) };
            var text = new TextBlock { Text = day.Day.ToString(), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Opacity = day.Month == _month.Month ? 1 : 0.45 };
            if (today) { cell.SetResourceReference(Border.BackgroundProperty, "Accent"); text.Foreground = (Brush)FindResource("OnAccent"); text.FontWeight = FontWeights.SemiBold; }
            cell.Child = text; Days.Children.Add(cell);
        }
    }
}
