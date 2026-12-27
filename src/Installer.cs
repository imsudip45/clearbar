using System.Diagnostics;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using Microsoft.Win32;

namespace Clearbar;

/// <summary>
/// clearbar-setup.exe is clearbar itself. Started under that name it copies itself to the user's own programs folder, adds a line to the
/// Start menu and one to Windows' list of installed apps. No administrator rights, nothing outside the user's own part of Windows.
/// </summary>
internal static class Installer
{
    public static string Home { get; } = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "clearbar");
    private static string Exe => Path.Combine(Home, "clearbar.exe");
    private static string Old => Path.Combine(Home, "clearbar.old.exe");
    private static string Link => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "clearbar.lnk");
    private const string Listed = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\clearbar", Up = "Local\\clearbar-up";

    public static bool IsSetup(string[] args) => args.Contains("--install") || Path.GetFileName(Environment.ProcessPath ?? "").StartsWith("clearbar-setup", StringComparison.OrdinalIgnoreCase);

    // ---- installing ----

    public static void Install()
    {
        if (typeof(Installer).Assembly.Location.Length > 0) throw new InvalidOperationException("This copy cannot be installed. Use clearbar-setup.exe instead.");
        var data = Packaged.InstalledFolder; Directory.CreateDirectory(data); Directory.CreateDirectory(Home);
        bool again = File.Exists(Exe), known = File.Exists(Path.Combine(data, "settings.json"));
        var before = Running().Select(p => Path.GetDirectoryName(Native.Program((uint)p.Id).Path)).FirstOrDefault(p => p is { Length: > 0 } && !p.Equals(Home, StringComparison.OrdinalIgnoreCase));
        StopRunning();
        // Someone who used clearbar from a folder keeps the look and the pins.
        if (!known && before != null)
            foreach (var f in new[] { "settings.json", "pins.json", "tray.json" })
                if (File.Exists(Path.Combine(before, f))) File.Copy(Path.Combine(before, f), Path.Combine(data, f));
        var fresh = Exe + ".new"; File.Copy(Environment.ProcessPath!, fresh, true); File.Move(fresh, Exe, true);
        Register();
        Process.Start(new ProcessStartInfo(Exe, again && known ? "" : "--first") { UseShellExecute = true, WorkingDirectory = Home });
    }

    private static void Register()
    {
        dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
        var link = shell.CreateShortcut(Link); link.TargetPath = Exe; link.WorkingDirectory = Home; link.Description = "A floating glass bar"; link.Save();
        using var k = Registry.CurrentUser.CreateSubKey(Listed);
        k.SetValue("DisplayName", "clearbar"); k.SetValue("DisplayVersion", Updates.Mine.ToString()); k.SetValue("Publisher", "The clearbar authors"); k.SetValue("DisplayIcon", Exe);
        k.SetValue("InstallLocation", Home); k.SetValue("UninstallString", $"\"{Exe}\" --uninstall"); k.SetValue("QuietUninstallString", $"\"{Exe}\" --uninstall --quiet");
        k.SetValue("EstimatedSize", (int)(new FileInfo(Exe).Length / 1024)); k.SetValue("NoModify", 1); k.SetValue("NoRepair", 1); k.SetValue("URLInfoAbout", "https://github.com/imsudip45/clearbar");
    }

    private static IEnumerable<Process> Running() { int session = Process.GetCurrentProcess().SessionId; return Process.GetProcessesByName("clearbar").Where(p => p.Id != Environment.ProcessId && p.SessionId == session); }

    /// <summary>Asks a running clearbar to quit, which brings the Windows taskbar back, and waits for it.</summary>
    private static void StopRunning()
    {
        if (EventWaitHandle.TryOpenExisting("Local\\clearbar-quit", out var quit)) using (quit) quit.Set();
        for (int i = 0; i < 80 && Running().Any(); i++) Thread.Sleep(100);
        if (Running().Any()) throw new IOException("clearbar is still running. Quit it, then try again.");
    }

    // ---- removing ----

    public static void Remove(bool settingsToo)
    {
        StopRunning(); Startup.Forget();
        using (var k = Registry.CurrentUser.OpenSubKey(Listed)) if (k != null) Registry.CurrentUser.DeleteSubKey(Listed, false);
        Delete(Link); Delete(Old); Delete(Exe + ".new");
        if (settingsToo)
        {
            foreach (var f in new[] { "settings.json", "pins.json", "tray.json", "files.cache", "packs.json", "clearbar.log", @"update\new.exe" }) Delete(Path.Combine(Packaged.InstalledFolder, f));
            Empty(Path.Combine(Packaged.InstalledFolder, "update")); Empty(Packaged.InstalledFolder);
        }
        // A running program can't delete its own file, but it can move it away: Windows clears that folder now and then.
        if (Packaged.Installed) File.Move(Environment.ProcessPath!, Path.Combine(Path.GetTempPath(), $"clearbar-removed-{Environment.TickCount64}.exe")); else Delete(Exe);
        Environment.CurrentDirectory = Path.GetTempPath(); Empty(Home);
    }
    private static void Delete(string file) { try { File.Delete(file); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { } }
    /// <summary>Only a folder with nothing left in it.</summary>
    private static void Empty(string folder) { try { if (Directory.Exists(folder) && !Directory.EnumerateFileSystemEntries(folder).Any()) Directory.Delete(folder); } catch (IOException) { } }

    // ---- updating ----

    /// <summary>Puts the new version in place and quits. The old one stays beside it, and watches over the new one's first seconds.</summary>
    public static void Swap(string file)
    {
        File.Move(Exe, Old, true); // allowed while it runs
        try { File.Move(file, Exe); } catch { File.Move(Old, Exe); throw; }
        Process.Start(new ProcessStartInfo(Old, $"--swap {Environment.ProcessId}") { UseShellExecute = false, CreateNoWindow = true });
        ((App)Application.Current).Quit();
    }

    /// <summary>Runs in the old version: starts the new one, and goes back if that does not come up.</summary>
    public static void Watch(int pid)
    {
        try { using var p = Process.GetProcessById(pid); p.WaitForExit(15000); } catch (ArgumentException) { /* gone already */ }
        using var up = new EventWaitHandle(false, EventResetMode.ManualReset, Up);
        var version = FileVersionInfo.GetVersionInfo(Exe).FileVersion ?? "";
        bool good = false;
        try { using var n = Process.Start(new ProcessStartInfo(Exe, "--updated") { UseShellExecute = false, WorkingDirectory = Home })!; for (int i = 0; i < 200 && !good && !n.HasExited; i++) good = up.WaitOne(200); good &= !n.HasExited; if (!good && !n.HasExited) { n.Kill(); n.WaitForExit(5000); } }
        catch (Exception e) { Log.Write("update", e); }
        if (good) return;
        Log.Write("update", new InvalidOperationException($"version {version} did not start; went back to the one before"));
        File.Move(Exe, Path.Combine(Packaged.InstalledFolder, "update", "new.exe"), true); File.Move(Old, Exe);
        Process.Start(new ProcessStartInfo(Exe, $"--skip {(Version.TryParse(version, out var v) ? $"{v.Major}.{v.Minor}.{Math.Max(0, v.Build)}" : "")}") { UseShellExecute = false, WorkingDirectory = Home });
    }

    /// <summary>The new version tells the old one that it is up, and tidies up after it.</summary>
    public static async void Settle(bool updated)
    {
        if (!Packaged.Installed) return;
        if (updated) { if (EventWaitHandle.TryOpenExisting(Up, out var up)) using (up) up.Set(); try { Register(); } catch (Exception e) { Log.Write("update", e); } }
        await Task.Delay(20000); Delete(Old);
    }

    // ---- the window ----

    public static void Ask(bool remove)
    {
        var app = Application.Current; Brush quiet = (Brush)app.FindResource("Quiet"); Style press = (Style)app.FindResource("Press");
        bool there = File.Exists(Exe);
        var w = new Window { Title = remove ? "Remove clearbar" : "Install clearbar", WindowStyle = WindowStyle.None, AllowsTransparency = true, Background = Brushes.Transparent, ResizeMode = ResizeMode.NoResize, SizeToContent = SizeToContent.Height, Width = 476, WindowStartupLocation = WindowStartupLocation.CenterScreen, FontFamily = (FontFamily)app.FindResource("Text"), FontSize = 14 };
        var text = new TextBlock { TextWrapping = TextWrapping.Wrap, Foreground = quiet, LineHeight = 21, Text = remove ? "The Windows taskbar will be restored." : there ? $"This updates clearbar to version {Updates.Mine}. Your settings will be kept." : "clearbar replaces the Windows taskbar and opens when you sign in. You can change both in Settings at any time." };
        var keep = new Toggle { Style = (Style)app.FindResource("Switch"), IsChecked = true, HorizontalAlignment = HorizontalAlignment.Left };
        System.Windows.Automation.AutomationProperties.SetName(keep, "Keep my settings");
        var buttons = new UniformGrid { Rows = 1, HorizontalAlignment = HorizontalAlignment.Right, Margin = new Thickness(0, 22, -4, 0) };
        Button Add(string name, string back) { var b = new Button { Style = press, Height = 42, MinWidth = 112, Margin = new Thickness(4, 0, 4, 0), Background = (Brush)app.FindResource(back), Content = new TextBlock { Text = name, FontWeight = FontWeights.SemiBold } }; System.Windows.Automation.AutomationProperties.SetName(b, name); buttons.Children.Add(b); return b; }
        var no = Add("Cancel", "Tile"); var yes = Add(remove ? "Remove" : there ? "Update" : "Install", "AccentSoft"); no.IsCancel = true; yes.IsDefault = true;
        var title = new TextBlock { Text = remove ? "Remove clearbar?" : "clearbar", FontSize = 26, FontWeight = FontWeights.SemiBold, FontFamily = (FontFamily)app.FindResource("Big"), Margin = new Thickness(0, 0, 0, 8) };
        var all = new StackPanel { Children = { title, text } };
        if (remove) all.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 16, 0, 0), Children = { keep, new TextBlock { Text = "Keep my settings", Margin = new Thickness(12, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center } } });
        all.Children.Add(buttons);
        w.Content = new GlassPanel { Radius = new CornerRadius(26), Margin = new Thickness(28), Padding = new Thickness(26, 22, 26, 20), Content = all };
        w.MouseLeftButtonDown += (_, e) => { if (e.ButtonState == System.Windows.Input.MouseButtonState.Pressed) w.DragMove(); };
        no.Click += (_, _) => w.Close();
        yes.Click += async (_, _) =>
        {
            yes.IsEnabled = no.IsEnabled = false; text.Text = remove ? "Removing…" : "Installing…"; bool settingsToo = keep.IsChecked != true;
            var problem = await Task.Run(() => { try { if (remove) Remove(settingsToo); else Install(); return null; } catch (Exception e) { return e.Message; } });
            if (problem == null) { w.Close(); return; }
            text.Text = problem; no.IsEnabled = yes.IsEnabled = true;
        };
        w.ShowDialog();
    }
}
