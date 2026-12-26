using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Diagnostics;
using System.Text.Json;
using System.Windows.Media;

namespace Clearbar;

/// <summary>One program on the bar: pinned, open, or both.</summary>
public sealed class AppItem : INotifyPropertyChanged
{
    public required string Key { get; init; }
    /// <summary>What Windows opens to start it: a program path or shell:AppsFolder\id.</summary>
    public required string Target { get; init; }
    public required string Name { get; init; }
    public ImageSource? Icon { get; init; }
    public List<IntPtr> Windows { get; private set; } = new();
    public bool Pinned { get; set; }
    public bool Running => Windows.Count > 0;
    public bool Active { get; private set; }
    public string Label => Running ? $"{Name}, {Windows.Count} open" : Name;
    public event PropertyChangedEventHandler? PropertyChanged;

    public void Update(List<IntPtr> windows, IntPtr front)
    {
        bool active = windows.Contains(front);
        if (active == Active && windows.SequenceEqual(Windows)) return;
        Windows = windows; Active = active;
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(null));
    }
}

/// <summary>Keeps the list of programs in step with the open windows.</summary>
internal sealed class AppList
{
    private readonly string _pinFile = Path.Combine(Packaged.Folder, "pins.json");
    private readonly List<string> _pins;
    private readonly uint _self = (uint)Environment.ProcessId;
    public ObservableCollection<AppItem> Items { get; } = new();

    public AppList() => _pins = LoadPins();

    public void Refresh()
    {
        var open = new List<(string Target, IntPtr Window)>();
        Native.EnumWindows((h, _) => { if (IsAppWindow(h) && TargetOf(h) is { } t) open.Add((t, h)); return true; }, IntPtr.Zero);
        var front = Native.GetForegroundWindow();
        var groups = open.GroupBy(o => o.Target, StringComparer.OrdinalIgnoreCase)
            .ToDictionary(g => g.Key, g => g.Select(x => x.Window).OrderBy(x => x).ToList(), StringComparer.OrdinalIgnoreCase);

        for (int i = Items.Count - 1; i >= 0; i--)
            if (!Items[i].Pinned && !groups.ContainsKey(Items[i].Key)) Items.RemoveAt(i);
        foreach (var pin in _pins) if (Find(pin) == null) Add(pin, true);
        foreach (var t in groups.Keys) if (Find(t) == null) Add(t, false);
        foreach (var item in Items) item.Update(groups.GetValueOrDefault(item.Key) ?? new(), front);
    }

    private AppItem? Find(string key) => Items.FirstOrDefault(i => i.Key.Equals(key, StringComparison.OrdinalIgnoreCase));

    private void Add(string target, bool pinned)
    {
        if (pinned && !target.StartsWith("shell:") && !File.Exists(target)) return;
        var item = new AppItem { Key = target, Target = target, Name = NameOf(target), Icon = Icons.Get(target), Pinned = pinned };
        if (pinned) Items.Insert(Items.Count(i => i.Pinned), item); else Items.Add(item);
    }

    public static string NameOf(string target)
    {
        if (Path.GetFileName(target).Equals("explorer.exe", StringComparison.OrdinalIgnoreCase)) return "File Explorer";
        if (!target.StartsWith("shell:"))
            try { if (FileVersionInfo.GetVersionInfo(target).FileDescription is { Length: > 0 } d) return d.Trim(); } catch { }
        return Icons.Name(target) ?? Path.GetFileNameWithoutExtension(target);
    }

    private bool IsAppWindow(IntPtr h)
    {
        if (!Native.IsWindowVisible(h)) return false;
        const long tool = 0x80, app = 0x40000, noActivate = 0x08000000;
        long ex = Native.GetWindowLong(h, -20).ToInt64();
        if ((ex & tool) != 0 || ((ex & noActivate) != 0 && (ex & app) == 0)) return false;
        if (Native.GetWindow(h, 4) != IntPtr.Zero && (ex & app) == 0) return false;
        if (Native.DwmGetWindowAttribute(h, 14, out var cloaked, 4) == 0 && cloaked != 0) return false;
        if (Native.Text(h).Length == 0) return false;
        Native.GetWindowThreadProcessId(h, out var pid);
        return pid != _self && Native.Class(h) is not ("Progman" or "WorkerW" or "Shell_TrayWnd");
    }

    private string? TargetOf(IntPtr h)
    {
        Native.GetWindowThreadProcessId(h, out var pid);
        // Store apps draw inside a window that belongs to another program; the real one is a child.
        if (Native.Class(h) == "ApplicationFrameWindow")
        {
            uint inner = 0, outer = pid;
            Native.EnumChildWindows(h, (c, _) => { Native.GetWindowThreadProcessId(c, out var p); if (p != outer) { inner = p; return false; } return true; }, IntPtr.Zero);
            if (inner == 0) return null;
            pid = inner;
        }
        var (path, id) = Native.Program(pid);
        return id != null ? "shell:AppsFolder\\" + id : path.Length > 0 ? path : null;
    }

    public void TogglePin(AppItem item)
    {
        if (item.Pinned) _pins.RemoveAll(p => p.Equals(item.Key, StringComparison.OrdinalIgnoreCase)); else _pins.Add(item.Key);
        item.Pinned = !item.Pinned;
        Items.Move(Items.IndexOf(item), Items.Count(i => i.Pinned) - (item.Pinned ? 1 : 0));
        try { File.WriteAllText(_pinFile, JsonSerializer.Serialize(_pins, new JsonSerializerOptions { WriteIndented = true })); } catch (Exception e) { Log.Write("pins", e); }
        Refresh();
    }

    /// <summary>Our own pins, or, the first time, the ones on the Windows taskbar.</summary>
    private List<string> LoadPins()
    {
        try { if (File.Exists(_pinFile)) return JsonSerializer.Deserialize<List<string>>(File.ReadAllText(_pinFile)) ?? new(); }
        catch (Exception e) { Log.Write("pins", e); }
        var pins = new List<string>();
        try
        {
            var folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), @"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
            dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
            foreach (var link in Directory.EnumerateFiles(folder, "*.lnk"))
            {
                string target = shell.CreateShortcut(link).TargetPath;
                if (target.Length == 0 && Path.GetFileName(link).StartsWith("File Explorer")) target = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe");
                if (File.Exists(target) && !pins.Contains(target, StringComparer.OrdinalIgnoreCase)) pins.Add(target);
            }
        }
        catch (Exception e) { Log.Write("taskbar pins", e); }
        return pins;
    }
}

internal static class Shell
{
    public static void Open(string target)
    {
        try
        {
            if (Packaged.Is) { if (target.StartsWith("shell:")) ByExplorer.Start("explorer.exe", $"\"{target}\""); else ByExplorer.Start(target); }
            else if (target.StartsWith("shell:")) Process.Start("explorer.exe", $"\"{target}\"");
            else Process.Start(new ProcessStartInfo(target) { UseShellExecute = true });
        }
        catch (Exception e) { Log.Write("open " + target, e); }
    }
    public static void Reveal(string path) { try { var select = $"/select,\"{path}\""; if (Packaged.Is) ByExplorer.Start("explorer.exe", select); else Process.Start("explorer.exe", select); } catch (Exception e) { Log.Write("show " + path, e); } }
    public static void Show(IntPtr h) { if (Native.IsIconic(h)) Native.ShowWindowAsync(h, 9); Native.SetForegroundWindow(h); }
    public static void Minimise(IntPtr h) => Native.ShowWindowAsync(h, 6);
    public static void Close(IntPtr h) => Native.PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero);
}
