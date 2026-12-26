using System.IO.Compression;

namespace Clearbar;

/// <summary>
/// The names of all files Windows has indexed, held in memory, so that a search never waits for the disk.
/// They are read once from the Windows index, kept in files.cache beside the program, and topped up with what is new.
/// </summary>
internal static class FileIndex
{
    public sealed record Entry(string Path, string Lower, long Modified, bool Folder, bool Noise);
    private static volatile Entry[] _all = Array.Empty<Entry>();
    private static DateTime _asOf = DateTime.MinValue;
    private static int _busy;
    private static readonly string Cache = System.IO.Path.Combine(AppContext.BaseDirectory, "files.cache");
    private static readonly string[] Skipped = { @"\node_modules\", @"\.git\", @"\AppData\", @"\$Recycle.Bin\", @"\__pycache__\", @"\site-packages\", @"\Start Menu\" };
    private static readonly string[] Noisy = { @"\obj\", @"\bin\", @"\build\", @"\dist\", @"\vendor\", @"\.", @"\Program Files", @"\ProgramData\", @"\Windows\" };

    public static int Count => _all.Length;

    /// <summary>Reads the saved list, then asks Windows for what changed. Runs beside everything else.</summary>
    public static void Refresh()
    {
        if (Interlocked.Exchange(ref _busy, 1) == 1) return;
        var t = new Thread(() =>
        {
            try
            {
                bool first = _all.Length == 0;
                if (first) { ReadCache(); if (_all.Length > 0) Ready(); }
                bool whole = _asOf == DateTime.MinValue || DateTime.UtcNow - _asOf > TimeSpan.FromDays(7);
                if (!whole && DateTime.UtcNow - _asOf < TimeSpan.FromSeconds(20)) return;
                var started = DateTime.UtcNow.AddMinutes(-1);
                var found = Ask(whole ? null : _asOf);
                if (whole) _all = found.ToArray();
                else if (found.Count > 0)
                {
                    var fresh = found.GroupBy(f => f.Path, StringComparer.OrdinalIgnoreCase).ToDictionary(g => g.Key, g => g.Last(), StringComparer.OrdinalIgnoreCase);
                    _all = _all.Where(e => !fresh.ContainsKey(e.Path)).Concat(fresh.Values).ToArray();
                }
                _asOf = started;
                if (whole || found.Count > 0) WriteCache();
                if (whole) Ready(); else if (found.Count > 0) GC.Collect();
            }
            catch (Exception e) { Log.Write("file list", e); }
            finally { Volatile.Write(ref _busy, 0); }
        }) { IsBackground = true, Priority = ThreadPriority.BelowNormal };
        t.Start();
    }

    /// <summary>Runs a few searches, so that .NET has the fast version of the code ready, and hands back the memory the reading took.</summary>
    private static void Ready()
    {
        for (int i = 0; i < 40; i++) SearchIndex.Find(i % 4 == 0 ? "re" : i % 4 == 1 ? "note" : i % 4 == 2 ? "set" : "a b");
        System.Runtime.GCSettings.LargeObjectHeapCompactionMode = System.Runtime.GCLargeObjectHeapCompactionMode.CompactOnce;
        GC.Collect(2, GCCollectionMode.Aggressive, true, true);
    }

    private static Entry? Make(string path, long modified, bool folder)
    {
        foreach (var s in Skipped) if (path.Contains(s, StringComparison.OrdinalIgnoreCase)) return null;
        bool noise = false;
        foreach (var s in Noisy) if (path.Contains(s, StringComparison.OrdinalIgnoreCase)) { noise = true; break; }
        return new Entry(path, System.IO.Path.GetFileName(path).ToLowerInvariant(), modified, folder, noise);
    }

    private static List<Entry> Ask(DateTime? since)
    {
        var list = new List<Entry>();
        long shown = Environment.TickCount64;
        dynamic db = Activator.CreateInstance(Type.GetTypeFromProgID("ADODB.Connection")!)!;
        db.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';");
        db.CommandTimeout = 0; // the first reading takes longer than the usual 30 seconds
        try
        {
            dynamic rows = db.Execute("SELECT System.ItemPathDisplay, System.DateModified, System.ItemType FROM SystemIndex WHERE SCOPE='file:'" +
                (since is { } s ? $" AND System.Search.GatherTime > '{s:yyyy/MM/dd HH:mm:ss}'" : ""));
            while (!rows.EOF)
            {
                var block = (Array)rows.GetRows(2000);
                for (int i = 0; i < block.GetLength(1); i++)
                    if (block.GetValue(0, i) is string path && Make(path, block.GetValue(1, i) is DateTime d ? d.Ticks : 0, block.GetValue(2, i) as string == "Directory") is { } e) list.Add(e);
                if (since == null && Environment.TickCount64 - shown > 2000) { shown = Environment.TickCount64; _all = list.ToArray(); } // usable while it still reads
            }
        }
        finally { db.Close(); }
        return list;
    }

    private static void ReadCache()
    {
        if (!File.Exists(Cache)) return;
        try
        {
            using var r = new BinaryReader(new BufferedStream(new GZipStream(File.OpenRead(Cache), CompressionMode.Decompress), 1 << 16));
            if (r.ReadInt32() != 1) return;
            var asOf = new DateTime(r.ReadInt64(), DateTimeKind.Utc);
            var list = new List<Entry>(r.ReadInt32());
            for (int i = list.Capacity; i > 0; i--) if (Make(r.ReadString(), r.ReadInt64(), r.ReadBoolean()) is { } e) list.Add(e);
            _all = list.ToArray(); _asOf = asOf;
        }
        catch (Exception e) { Log.Write("saved file list", e); }
    }

    private static void WriteCache()
    {
        var all = _all; var temp = Cache + ".new";
        using (var w = new BinaryWriter(new BufferedStream(new GZipStream(File.Create(temp), CompressionLevel.Fastest), 1 << 16)))
        {
            w.Write(1); w.Write(_asOf.Ticks); w.Write(all.Length);
            foreach (var e in all) { w.Write(e.Path); w.Write(e.Modified); w.Write(e.Folder); }
        }
        File.Move(temp, Cache, true);
    }

    /// <summary>The best matches: names that start with the words first, then recent ones before old ones.</summary>
    public static List<Entry> Find(string query, int count)
    {
        var words = query.ToLowerInvariant().Split(' ', StringSplitOptions.RemoveEmptyEntries);
        var all = _all;
        if (words.Length == 0 || query.Trim().Length < 2 || all.Length == 0) return new();
        long now = DateTime.UtcNow.Ticks;
        int parts = Math.Clamp(Environment.ProcessorCount / 2, 1, 8), keep = count * 4;
        var best = new List<(double Score, Entry E)>[parts];
        Parallel.For(0, parts, p =>
        {
            var top = new List<(double Score, Entry E)>(keep + 1);
            for (int i = (int)((long)all.Length * p / parts), end = (int)((long)all.Length * (p + 1) / parts); i < end; i++)
            {
                var e = all[i]; double score = 0; bool ok = true;
                foreach (var w in words)
                {
                    int at = e.Lower.IndexOf(w, StringComparison.Ordinal);
                    if (at < 0) { ok = false; break; }
                    score += at == 0 ? 0 : char.IsLetterOrDigit(e.Lower[at - 1]) ? 60 : 20;
                }
                if (!ok) continue;
                score += (e.Noise ? 80 : 0) + Math.Min(e.Lower.Length, 60) * 0.3 + Math.Min((now - e.Modified) / (double)TimeSpan.TicksPerDay, 730) * 0.03;
                if (top.Count == keep && score >= top[^1].Score) continue;
                int j = top.Count; while (j > 0 && top[j - 1].Score > score) j--;
                top.Insert(j, (score, e)); if (top.Count > keep) top.RemoveAt(keep);
            }
            best[p] = top;
        });
        return best.SelectMany(b => b).OrderBy(b => b.Score).Select(b => b.E).GroupBy(e => e.Lower).SelectMany(g => g.Take(2)).Where(e => e.Folder ? Directory.Exists(e.Path) : File.Exists(e.Path)).Take(count).ToList();
    }
}
