using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;

namespace Clearbar;

/// <summary>Small movements inside a panel, such as turning a page. Whole windows are moved by <see cref="Stage"/>.</summary>
internal static class Motion
{
    /// <summary>False when Windows is told to show no animations.</summary>
    public static bool On => SystemParameters.ClientAreaAnimation;

    /// <summary>Fades and glides in from a little way off.</summary>
    public static void In(FrameworkElement e, double dx, double dy, int ms)
    {
        if (!On) return;
        ms = (int)(ms * Theme.Time);
        if (e.RenderTransform is not TranslateTransform { IsFrozen: false } move) e.RenderTransform = move = new TranslateTransform();
        var ease = new QuinticEase { EasingMode = EasingMode.EaseOut };
        move.BeginAnimation(TranslateTransform.XProperty, new DoubleAnimation(dx, 0, TimeSpan.FromMilliseconds(ms)) { EasingFunction = ease });
        move.BeginAnimation(TranslateTransform.YProperty, new DoubleAnimation(dy, 0, TimeSpan.FromMilliseconds(ms)) { EasingFunction = ease });
        e.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(ms * 0.6)));
    }
}
