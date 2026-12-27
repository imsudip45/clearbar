using Microsoft.Win32;

namespace Clearbar;

/// <summary>Starting when you sign in. Off unless switched on; one line in your own part of the registry, taken out again when switched off.</summary>
internal static class Startup
{
    private const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run", Approved = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", Name = "clearbar";
    private static string Command => $"\"{Environment.ProcessPath}\"";

    /// <summary>What Windows will really do: also false when it was switched off in Task Manager, or clearbar has moved.</summary>
    public static bool On
    {
        get
        {
            if (Packaged.Is) return StartupTask.Now is StartupTask.State.On or StartupTask.State.OnByPolicy;
            try
            {
                using var run = Registry.CurrentUser.OpenSubKey(Run); using var approved = Registry.CurrentUser.OpenSubKey(Approved);
                return Command.Equals(run?.GetValue(Name) as string, StringComparison.OrdinalIgnoreCase) && !(approved?.GetValue(Name) is byte[] { Length: > 0 } b && (b[0] & 1) == 1);
            }
            catch { return false; }
        }
    }

    /// <summary>When clearbar is removed.</summary>
    public static void Forget() { try { using var run = Registry.CurrentUser.OpenSubKey(Run, true); if (run?.GetValue(Name) is string s && s.Contains(Installer.Home, StringComparison.OrdinalIgnoreCase)) run.DeleteValue(Name, false); } catch (Exception e) { Log.Write("start with Windows", e); } }

    public static void Switch(bool on)
    {
        if (Packaged.Is) { StartupTask.Switch(on); return; }
        try
        {
            using var run = Registry.CurrentUser.CreateSubKey(Run); using var approved = Registry.CurrentUser.OpenSubKey(Approved, true);
            approved?.DeleteValue(Name, false); // Task Manager's note about clearbar
            if (on) run.SetValue(Name, Command); else run.DeleteValue(Name, false);
        }
        catch (Exception e) { Log.Write("start with Windows", e); }
    }
}
