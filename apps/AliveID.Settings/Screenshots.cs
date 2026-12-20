namespace AliveID.Settings;

/// Renders the window to PNG with GTK's own renderer, so it works without a
/// screenshot portal (used for docs and to check the UI after changes).
static class Screenshots
{
    public static async Task CaptureAll(MainWindow win, string dir, string gameQuery, Action done)
    {
        Directory.CreateDirectory(dir);
        await Task.Delay(1500);   // let the doctor finish and layout settle
        foreach (var page in new[] { "overview", "power", "games", "doctor" })
        {
            win.Stack.VisibleChildName = page;
            if (page == "games") await win.SearchFor(gameQuery);
            await Task.Delay(600);
            Save(win.Window, Path.Combine(dir, $"settings-{page}.png"));
        }
        done();
    }

    static void Save(Gtk.Window window, string path)
    {
        var w = window.GetWidth();
        var h = window.GetHeight();
        var paintable = Gtk.WidgetPaintable.New(window);
        var snapshot = Gtk.Snapshot.New();
        paintable.Snapshot(snapshot, w, h);
        var node = snapshot.ToNode();
        if (node is null) return;
        var renderer = window.GetRenderer() ?? throw new InvalidOperationException("no renderer");
        var texture = renderer.RenderTexture(node, null);
        texture.SaveToPng(path);
        Console.WriteLine($"saved {path} ({w}x{h})");
    }
}
