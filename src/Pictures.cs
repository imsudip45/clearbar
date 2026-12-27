using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace Clearbar;

/// <summary>
/// "clearbar.exe --pictures folder" draws the bar and its panels with made-up contents, for the README and to look at a change.
/// Nothing of the real screen, networks or programs gets into them, and the bar that is running is left alone.
/// </summary>
internal static class Pictures
{
    /// <summary>Only those whose name begins like this.</summary>
    internal static string Only = "";
    public static async Task Draw(string folder)
    {
        Directory.CreateDirectory(folder);
        Only = Environment.GetEnvironmentVariable("CLEARBAR_ONLY") ?? ""; Glass.Choose(true); Glass.Sample(); Meter.Sample = true; ClockFace.Fixed = new DateTime(DateTime.Now.Year, 12, 27, 16, 40, 12);
        var programs = new[] { ("File Explorer", @"%windir%\explorer.exe"), ("Notepad", @"%windir%\System32\notepad.exe"), ("Character Map", @"%windir%\System32\charmap.exe"), ("Task Manager", @"%windir%\System32\Taskmgr.exe") }
            .Select(p => (Name: p.Item1, Path: Environment.ExpandEnvironmentVariables(p.Item2))).Select(p => new AppItem { Key = p.Path, Target = p.Path, Name = p.Name, Icon = Icons.Get(p.Path), Pinned = true }).ToList();
        programs[0].Update(new() { 1 }, 0); programs[1].Update(new() { 2 }, 2); programs[2].Update(new() { 3 }, 0); programs[2].Call();

        foreach (var pack in Packs.All.Select(p => p.Id).Prepend(""))
        {
            Theme.Now.Pack = pack; Theme.Now.Parts = pack == "" ? new() { "meter", "timer" } : new(); Theme.Apply();
            var bar = new BarWindow(); var below = bar.Picture(programs, pack == ""); below.VerticalAlignment = VerticalAlignment.Bottom;
            await Save(new Grid { Children = { bar.TopPicture(1280), below } }, 1280, pack == "" ? 720 : 210, Path.Combine(folder, $"bar{(pack == "" ? "" : "-" + pack)}.png"));
        }
        Theme.Now.Pack = "christmas"; Theme.Apply();
        await Tabs("options", folder);
        Theme.Now.Pack = ""; Theme.Apply();
        foreach (var page in new[] { "main", "edit", "wifi", "password", "bluetooth", "sound" })
        {
            if (page == "edit") Theme.Now.Tiles = new() { "wifi", "bluetooth", "sound", "dark|small", "mic|small", "night", "snip|small", "awake|small" }; Theme.Now.QuickHides = page == "edit" ? new() { "brightness" } : new();
            var q = new QuickPanel(); q.Sample(page); if (page == "edit") { Theme.Now.Tiles = null; Theme.Now.QuickHides = new(); }
            await Save(Take(q), q.Width, q.Height, Path.Combine(folder, $"quick-{page}.png"));
        }
        var start = new StartPanel(); start.Sample(programs.Concat(new[] { ("Paint", "mspaint.exe"), ("Command Prompt", "cmd.exe"), ("Registry Editor", "regedit.exe") }.Select(p => (p.Item1, Path: Environment.ExpandEnvironmentVariables(p.Item2 == "regedit.exe" ? @"%windir%\" + p.Item2 : @"%windir%\System32\" + p.Item2))).Where(p => File.Exists(p.Path)).Select(p => new AppItem { Key = p.Path, Target = p.Path, Name = p.Item1 })).Select(p => { Icons.Get(p.Target); return new Result(p.Name, "", Kind.App, p.Target, p.Target); }).ToList());
        Icons.Get(Environment.ExpandEnvironmentVariables(@"%windir%\win.ini"));
        await Save(Take(start), start.Width, start.Height, Path.Combine(folder, "start.png"));
        var notices = new NoticesPanel(); notices.Sample(); await Save(Take(notices), notices.Width, notices.Height, Path.Combine(folder, "notifications.png"));
        await Save(Menus.Picture(Menus.ForStart(() => { })), 280, 480, Path.Combine(folder, "menu-start.png"));
        var monitor = new MonitorPanel(); monitor.Sample(); await Save(Take(monitor), monitor.Width, monitor.Height, Path.Combine(folder, "monitor.png"));
        var toast = new ToastWindow(new Notice(1, "Mail", "", "Lunch on Friday?", "The new place by the river has a table at one. Shall I book it for the four of us?", DateTime.Now)); await Save(Take(toast), toast.Width, toast.Height, Path.Combine(folder, "toast.png"));
        var level = new LevelWindow(); level.Set(Glyphs.Get("Sound2"), 64); await Save(Take(level), level.Width, level.Height, Path.Combine(folder, "level.png"));
        level = new LevelWindow(); level.Set(Glyphs.Get("Brightness"), 80); await Save(Take(level), level.Width, level.Height, Path.Combine(folder, "level-brightness.png"));
        var w = new WelcomePanel(() => { }); await Save(Take(w), w.Width, w.Height, Path.Combine(folder, "welcome.png"));
        var m = Menus.Picture(Menus.Power()); await Save(m, 280, 330, Path.Combine(folder, "menu-power.png"));
        m = Menus.Picture(Menus.ForBar("Alt+Space", () => { }, _ => { }, () => { }, () => { })); await Save(m, 280, 520, Path.Combine(folder, "menu.png"));
    }

    private static async Task Tabs(string name, string folder)
    {
        for (int i = 0; i < 8; i++) { var o = new OptionsPanel(); o.Show_(i); await Save(Take(o), o.Width, o.Height, Path.Combine(folder, $"{name}-{i}.png")); }
    }

    private static FrameworkElement Take(Window w) { var c = (FrameworkElement)w.Content; w.Content = null; return c; }

    private static async Task Save(FrameworkElement e, double w, double h, string file)
    {
        if (!Path.GetFileName(file).StartsWith(Only)) return;
        const double scale = 1.5;
        var back = new Border { Width = w, Height = h, Background = new ImageBrush(Glass.Image) { Stretch = Stretch.UniformToFill }, Child = e };
        var host = new Window { WindowStyle = WindowStyle.None, ShowInTaskbar = false, ShowActivated = false, ResizeMode = ResizeMode.NoResize, SizeToContent = SizeToContent.WidthAndHeight, Left = -20000, Top = -20000, Content = back, FontSize = 14, UseLayoutRounding = true };
        host.SetResourceReference(Control.FontFamilyProperty, "Text"); host.SetResourceReference(Control.ForegroundProperty, "Ink");
        host.Show();
        await Application.Current.Dispatcher.InvokeAsync(() => { }, DispatcherPriority.ApplicationIdle); await Task.Delay(350);
        var picture = new RenderTargetBitmap((int)(w * scale), (int)(h * scale), 96 * scale, 96 * scale, PixelFormats.Pbgra32); picture.Render(back);
        var png = new PngBitmapEncoder(); png.Frames.Add(BitmapFrame.Create(picture)); using (var s = File.Create(file)) png.Save(s);
        host.Close();
    }
}
