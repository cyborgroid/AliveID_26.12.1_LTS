// AliveID 설정 — C# (.NET 10) + GTK4/libadwaita through Gir.Core.
// Hardware logic lives in the Rust core; this app calls `aliveid --json`.
//
//   dotnet run                                  open the app
//   dotnet run -- --screenshot <dir> [query]    render every page to PNG and quit (docs/CI)

using AliveID.Settings;

Adw.Module.Initialize();

var screenshotDir = args.Length >= 2 && args[0] == "--screenshot" ? args[1] : null;
var gameQuery = args.Length >= 3 ? args[2] : "elden ring";

var app = Adw.Application.New("org.aliveid.Settings", Gio.ApplicationFlags.NonUnique);
app.OnActivate += async (_, _) =>
{
    var win = new MainWindow(app);
    win.Window.Present();
    await win.LoadStatus();
    _ = win.RunDoctor();

    if (screenshotDir != null)
        await Screenshots.CaptureAll(win, screenshotDir, gameQuery, () => app.Quit());
};
return app.RunWithSynchronizationContext([]);
