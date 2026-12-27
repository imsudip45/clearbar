using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;

namespace Clearbar;

/// <summary>Small movements inside a panel, such as turning a page. Whole windows are moved by <see cref="Stage"/>.</summary>
internal static class Motion
{
    /// <summary>False when Windows is told to show no animations.</summary>
    public static bool On => SystemParameters.ClientAreaAnimation;

    /// <summary>Glides to the right and out of sight, after a while.</summary>
    public static void Off(FrameworkElement e, double dx, int ms, int after)
    {
        ms = (int)(ms * Theme.Time); var wait = TimeSpan.FromMilliseconds(after * Theme.Time);
        if (e.RenderTransform is not TranslateTransform { IsFrozen: false } move) e.RenderTransform = move = new TranslateTransform();
        move.BeginAnimation(TranslateTransform.XProperty, new DoubleAnimation(0, dx, TimeSpan.FromMilliseconds(ms)) { BeginTime = wait, EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut } });
        e.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(e.Opacity, 0, TimeSpan.FromMilliseconds(ms * 0.9)) { BeginTime = wait, EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut } });
    }

    /// <summary>Changes a height from one value to another, and then leaves it to the layout again.</summary>
    public static Task Height(FrameworkElement e, double from, double to, int ms, bool free)
    {
        var done = new TaskCompletionSource();
        var a = new DoubleAnimation(from, to, TimeSpan.FromMilliseconds(ms * Theme.Time)) { EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut } };
        a.Completed += (_, _) => { if (free) e.BeginAnimation(FrameworkElement.HeightProperty, null); done.TrySetResult(); };
        e.BeginAnimation(FrameworkElement.HeightProperty, a); return done.Task;
    }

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
