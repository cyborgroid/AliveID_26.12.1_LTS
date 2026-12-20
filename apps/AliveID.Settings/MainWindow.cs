namespace AliveID.Settings;

/// <summary>
/// AliveID 설정: one place for everything about this laptop (stage 4 of the plan).
/// Pages: 개요 · 전원 · 게임 · 점검
/// </summary>
public sealed class MainWindow
{
    static readonly (string Id, string Label)[] Modes =
        [("quiet", "조용함"), ("balanced", "균형"), ("performance", "성능")];

    public Adw.ApplicationWindow Window { get; }
    public Adw.ViewStack Stack { get; }

    readonly Adw.ToastOverlay _toasts = Adw.ToastOverlay.New();
    bool _loading;   // true while filling widgets from status, so their signals don't write back
    Status? _status;

    // 개요
    readonly Adw.ActionRow _deviceRow = Row("기기");
    readonly Adw.ActionRow _osRow = Row("운영체제");
    readonly Adw.ActionRow _gpuRow = Row("외장 그래픽 (RTX)");
    readonly Gtk.Button _gpuFix = Gtk.Button.NewWithLabel("고치기");
    readonly Adw.ActionRow _displayRow = Row("화면");
    readonly Adw.ActionRow _thermalRow = Row("온도와 팬");
    readonly Adw.ActionRow _batteryRow = Row("배터리");
    readonly Adw.SwitchRow _chargeLimit = Adw.SwitchRow.New();

    // 전원
    readonly Adw.ComboRow _modeNow = Combo("지금 성능 모드", Modes.Select(m => m.Label));
    readonly Adw.SwitchRow _autoPower = Adw.SwitchRow.New();
    readonly Adw.ComboRow _batteryMode = Combo("배터리일 때", Modes.Select(m => m.Label));
    readonly Adw.ComboRow _acMode = Combo("전원 어댑터일 때", Modes.Select(m => m.Label));
    readonly Adw.SwitchRow _autoRefresh = Adw.SwitchRow.New();
    readonly Adw.ComboRow _batteryRefresh = Combo("배터리일 때 주사율", ["60Hz", "최대"]);
    readonly Adw.ActionRow _powerSource = Row("지금 전원");

    // 게임
    readonly Gtk.SearchEntry _gameSearch = Gtk.SearchEntry.New();
    readonly Adw.PreferencesGroup _gameResults = Adw.PreferencesGroup.New();
    readonly List<Gtk.Widget> _gameRows = [];

    // 점검
    readonly Adw.PreferencesGroup _checkGroup = Adw.PreferencesGroup.New();
    readonly List<Gtk.Widget> _checkRows = [];

    public MainWindow(Adw.Application app)
    {
        Window = Adw.ApplicationWindow.New(app);
        Window.Title = "AliveID 설정";
        Window.SetDefaultSize(860, 720);

        Stack = Adw.ViewStack.New();
        Stack.AddTitledWithIcon(BuildOverview(), "overview", "개요", "computer-symbolic");
        Stack.AddTitledWithIcon(BuildPower(), "power", "전원", "battery-full-charging-symbolic");
        Stack.AddTitledWithIcon(BuildGames(), "games", "게임", "input-gaming-symbolic");
        Stack.AddTitledWithIcon(BuildDoctor(), "doctor", "점검", "emblem-ok-symbolic");

        var switcher = Adw.ViewSwitcher.New();
        switcher.Stack = Stack;
        switcher.Policy = Adw.ViewSwitcherPolicy.Wide;

        var header = Adw.HeaderBar.New();
        header.TitleWidget = switcher;
        var refresh = Gtk.Button.NewFromIconName("view-refresh-symbolic");
        refresh.TooltipText = "새로 고침";
        refresh.OnClicked += async (_, _) => await LoadStatus();
        header.PackStart(refresh);

        var toolbar = Adw.ToolbarView.New();
        toolbar.AddTopBar(header);
        _toasts.Child = Stack;
        toolbar.Content = _toasts;
        Window.Content = toolbar;
    }

    // ---- building ------------------------------------------------------------------

    static Adw.ActionRow Row(string title)
    {
        var r = Adw.ActionRow.New();
        r.Title = title;
        r.Subtitle = "…";
        r.SubtitleSelectable = true;
        return r;
    }

    static Adw.ComboRow Combo(string title, IEnumerable<string> items)
    {
        var c = Adw.ComboRow.New();
        c.Title = title;
        c.Model = Gtk.StringList.New(items.ToArray());
        return c;
    }

    static Adw.PreferencesGroup Group(string title, string? description = null, params Gtk.Widget[] rows)
    {
        var g = Adw.PreferencesGroup.New();
        g.Title = title;
        if (description != null) g.Description = description;
        foreach (var r in rows) g.Add(r);
        return g;
    }

    static Adw.PreferencesPage Page(params Adw.PreferencesGroup[] groups)
    {
        var p = Adw.PreferencesPage.New();
        foreach (var g in groups) p.Add(g);
        return p;
    }

    static void OnToggled(Adw.SwitchRow row, Action<bool> handler) =>
        row.OnNotify += (_, e) => { if (e.Pspec.GetName() == "active") handler(row.Active); };

    static void OnSelected(Adw.ComboRow row, Action<uint> handler) =>
        row.OnNotify += (_, e) => { if (e.Pspec.GetName() == "selected") handler(row.Selected); };

    Gtk.Widget BuildOverview()
    {
        _gpuFix.Valign = Gtk.Align.Center;
        _gpuFix.AddCssClass("suggested-action");
        _gpuFix.Visible = false;
        _gpuFix.OnClicked += async (_, _) => await Do("NVIDIA 모듈을 설치하고 있어요…", AliveIdCli.NvidiaFix,
            "설치했어요. 재부팅하면 RTX가 켜져요");
        _gpuRow.AddSuffix(_gpuFix);

        _chargeLimit.Title = "충전 한도 (약 80%)";
        _chargeLimit.Subtitle = "배터리 수명을 위해 80% 근처에서 충전을 멈춰요";
        OnToggled(_chargeLimit, on =>
        {
            if (_loading) return;
            _ = Do(null, () => AliveIdCli.SetChargeLimit(on), on ? "충전 한도를 켰어요" : "충전 한도를 껐어요");
        });

        return Page(
            Group("이 기기", "AliveID OS가 공식 지원하는 Legion Pro 5 16IAX10H", _deviceRow, _osRow, _gpuRow, _displayRow, _thermalRow),
            Group("배터리", null, _batteryRow, _chargeLimit));
    }

    Gtk.Widget BuildPower()
    {
        OnSelected(_modeNow, i =>
        {
            if (_loading) return;
            var (id, label) = Modes[i];
            _ = Do(null, () => AliveIdCli.SetMode(id), $"성능 모드: {label}");
        });

        _autoPower.Title = "어댑터를 꽂고 뽑을 때 자동으로 바꾸기";
        _autoPower.Subtitle = "aliveid-powerd가 전원이 바뀌는 순간에만 적용해요. 직접 고른 모드는 다음 전환까지 유지돼요";
        OnToggled(_autoPower, on => SaveConfig("auto_power", on ? "true" : "false"));
        OnSelected(_batteryMode, i => SaveConfig("battery_mode", Modes[i].Id));
        OnSelected(_acMode, i => SaveConfig("ac_mode", Modes[i].Id));

        _autoRefresh.Title = "배터리일 때 화면 주사율 낮추기";
        _autoRefresh.Subtitle = "240Hz → 60Hz로 바꾸면 배터리가 눈에 띄게 오래가요";
        OnToggled(_autoRefresh, on => SaveConfig("auto_refresh", on ? "true" : "false"));
        OnSelected(_batteryRefresh, i => SaveConfig("battery_refresh", i == 0 ? "60" : "max"));

        return Page(
            Group("지금", null, _powerSource, _modeNow),
            Group("자동 전환", "맥처럼, 전원이 바뀌면 알아서 맞춰요", _autoPower, _batteryMode, _acMode, _autoRefresh, _batteryRefresh));
    }

    Gtk.Widget BuildGames()
    {
        _gameSearch.PlaceholderText = "게임 이름 또는 Steam 앱 ID (예: elden ring)";
        _gameSearch.Hexpand = true;
        _gameSearch.OnActivate += async (_, _) => await SearchGames();
        var go = Gtk.Button.NewWithLabel("확인");
        go.AddCssClass("suggested-action");
        go.OnClicked += async (_, _) => await SearchGames();

        var bar = Gtk.Box.New(Gtk.Orientation.Horizontal, 8);
        bar.Append(_gameSearch);
        bar.Append(go);

        var top = Group("설치 전에 확인하기", "ProtonDB 평가와 안티치트 정보를 모아서 AliveID OS에서 돌아가는지 알려 줘요");
        top.Add(bar);
        _gameResults.Title = "결과";
        _gameResults.Visible = false;
        return Page(top, _gameResults);
    }

    Gtk.Widget BuildDoctor()
    {
        _checkGroup.Title = "하드웨어 점검";
        _checkGroup.Description = "그래픽, 화면, 네트워크, 사운드, 팬, 배터리, 호환성 도구를 확인해요";
        var run = Gtk.Button.NewWithLabel("다시 점검");
        run.Valign = Gtk.Align.Center;
        run.OnClicked += async (_, _) => await RunDoctor();
        _checkGroup.HeaderSuffix = run;
        return Page(_checkGroup);
    }

    // ---- actions ---------------------------------------------------------------------

    void Toast(string text) => _toasts.AddToast(Adw.Toast.New(text));

    async Task Do(string? busy, Func<Task> action, string done)
    {
        if (busy != null) Toast(busy);
        try
        {
            await action();
            Toast(done);
        }
        catch (Exception e)
        {
            Toast(e.Message);
        }
        await LoadStatus();
    }

    void SaveConfig(string key, string value)
    {
        if (_loading) return;
        _ = Task.Run(async () => await AliveIdCli.SetConfig(key, value))
            .ContinueWith(t => { if (t.IsFaulted) GLib.Functions.IdleAdd(0, () => { Toast(t.Exception!.InnerException!.Message); return false; }); });
    }

    public async Task LoadStatus()
    {
        try
        {
            Fill(await AliveIdCli.GetStatus());
        }
        catch (Exception e)
        {
            Toast($"상태를 읽지 못했어요: {e.Message}");
        }
    }

    void Fill(Status s)
    {
        _status = s;
        _loading = true;
        try
        {
            _deviceRow.Subtitle = s.SupportedDevice ? $"{s.Device} · 공식 지원 기기" : $"{s.Device} · 공식 지원 기기가 아니에요";
            _osRow.Subtitle = $"AliveID OS {s.Version} · {s.Os} · 커널 {s.Kernel}";

            _gpuRow.Subtitle = s.Nvidia.Message + (s.Nvidia.FixPackage is { } p ? $"\n설치할 패키지: {p}" : "");
            _gpuFix.Visible = s.Nvidia.Present && !s.Nvidia.Ok && s.Nvidia.FixPackage != null;

            _displayRow.Subtitle = s.Display is { } d
                ? $"{d.Width}×{d.Height} · 지금 {d.CurrentHz}Hz · 지원 {string.Join(", ", d.Rates.Select(r => $"{r}Hz"))}"
                : "GNOME 세션에서만 확인할 수 있어요";
            var fans = string.Join(" · ", s.Fans.Select(f => $"{f.Key} {f.Value}rpm"));
            var pl = s.CpuPowerLimits.TryGetValue("ppt_pl1_spl", out var pl1) ? $" · CPU 지속 전력 {pl1}W" : "";
            _thermalRow.Subtitle = $"CPU {s.CpuTempC}°C · {fans}{pl}";

            if (s.Battery is { } b)
                _batteryRow.Subtitle = $"{b.Capacity}% · {KoStatus(b.Status)} · 건강도 {b.Health}% · 충전 {b.CycleCount}회"
                                       + (b.PowerW is > 0 ? $" · {b.PowerW}W 사용 중" : "");
            _chargeLimit.Sensitive = s.ChargeLimit != null;
            _chargeLimit.Active = s.ChargeLimit == true;

            _powerSource.Subtitle = s.OnAc switch { true => "전원 어댑터", false => "배터리", _ => "알 수 없음" };
            _modeNow.Selected = IndexOfMode(s.Mode);
            _autoPower.Active = s.Settings.AutoPower;
            _batteryMode.Selected = IndexOfMode(s.Settings.BatteryMode);
            _acMode.Selected = IndexOfMode(s.Settings.AcMode);
            _autoRefresh.Active = s.Settings.AutoRefresh;
            _batteryRefresh.Selected = s.Settings.BatteryRefresh == "max" ? 1u : 0u;
            foreach (var w in new Gtk.Widget[] { _batteryMode, _acMode, _autoRefresh, _batteryRefresh })
                w.Sensitive = s.Settings.AutoPower;
        }
        finally
        {
            _loading = false;
        }
    }

    static uint IndexOfMode(string? id)
    {
        var i = Array.FindIndex(Modes, m => m.Id == id);
        return i < 0 ? 1u : (uint)i;
    }

    static string KoStatus(string? s) => s switch
    {
        "Charging" => "충전 중",
        "Discharging" => "사용 중",
        "Full" => "가득 참",
        "Not charging" => "충전 멈춤",
        _ => s ?? "?",
    };

    public Task SearchFor(string query)
    {
        _gameSearch.SetText(query);
        return SearchGames();
    }

    async Task SearchGames()
    {
        var q = _gameSearch.GetText().Trim();
        if (q.Length == 0) return;
        foreach (var r in _gameRows) _gameResults.Remove(r);
        _gameRows.Clear();
        _gameResults.Visible = true;
        _gameResults.Description = $"'{q}' 확인 중…";
        try
        {
            var reports = await AliveIdCli.GameCheck(q);
            _gameResults.Description = reports.Count == 0 ? "맞는 게임을 찾지 못했어요" : null;
            foreach (var g in reports)
            {
                var row = Adw.ActionRow.New();
                row.Title = GLib.Functions.MarkupEscapeText(g.Name, -1);
                var details = new List<string> { g.VerdictLabel };
                if (g.ProtondbTier != null) details.Add($"ProtonDB {g.ProtondbTier} ({g.ProtondbReports}건)");
                if (g.AnticheatStatus != null) details.Add($"안티치트 {g.AnticheatStatus} ({string.Join(", ", g.Anticheats)})");
                row.Subtitle = GLib.Functions.MarkupEscapeText(string.Join(" · ", details), -1);
                row.AddPrefix(Gtk.Image.NewFromIconName(g.Verdict switch
                {
                    "native" or "works" => "emblem-ok-symbolic",
                    "partial" => "dialog-warning-symbolic",
                    "use_windows" => "action-unavailable-symbolic",
                    _ => "dialog-question-symbolic",
                }));
                var link = Gtk.LinkButton.NewWithLabel(g.ProtondbUrl, "ProtonDB");
                link.Valign = Gtk.Align.Center;
                row.AddSuffix(link);
                _gameResults.Add(row);
                _gameRows.Add(row);
            }
        }
        catch (Exception e)
        {
            _gameResults.Description = e.Message;
        }
    }

    public async Task RunDoctor()
    {
        foreach (var r in _checkRows) _checkGroup.Remove(r);
        _checkRows.Clear();
        try
        {
            var checks = await AliveIdCli.Doctor();
            foreach (var c in checks)
            {
                var row = Adw.ActionRow.New();
                row.Title = GLib.Functions.MarkupEscapeText(c.Item, -1);
                row.Subtitle = GLib.Functions.MarkupEscapeText(c.Fix is null ? c.Detail : $"{c.Detail}\n→ {c.Fix}", -1);
                var icon = Gtk.Image.NewFromIconName(c.Level switch
                {
                    "ok" => "emblem-ok-symbolic",
                    "warn" => "dialog-warning-symbolic",
                    _ => "dialog-error-symbolic",
                });
                icon.AddCssClass(c.Level switch { "ok" => "success", "warn" => "warning", _ => "error" });
                row.AddPrefix(icon);
                _checkGroup.Add(row);
                _checkRows.Add(row);
            }
            int n(string l) => checks.Count(c => c.Level == l);
            _checkGroup.Description = $"정상 {n("ok")} · 주의 {n("warn")} · 문제 {n("fail")}";
        }
        catch (Exception e)
        {
            _checkGroup.Description = e.Message;
        }
    }
}
