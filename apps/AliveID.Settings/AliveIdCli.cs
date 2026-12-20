using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace AliveID.Settings;

// Models mirror the Rust structs in crates/aliveid-core (serialized as snake_case).

public sealed record Battery(long? Capacity, string? Status, long? Health, double? PowerW,
    long? CycleCount, List<string> ChargeTypes, string? ChargeType);

public sealed record NvidiaHealth(bool Present, bool Ok, string Message, string? DriverPackage,
    string? FixPackage, bool PoweredOff);

public sealed record DisplayStatus(string Connector, int Width, int Height, uint CurrentHz, List<uint> Rates);

public sealed record UserSettings(bool AutoPower, string BatteryMode, string AcMode, bool AutoRefresh,
    string BatteryRefresh, string AcRefresh);

public sealed record Status(string Version, string Device, bool SupportedDevice, string Os, string Kernel,
    bool? OnAc, Battery? Battery, bool? ChargeLimit, string? Mode, string? ModeLabel, List<string> Modes,
    string? PlatformProfile, Dictionary<string, long> CpuPowerLimits, Dictionary<string, long> Fans,
    long? CpuTempC, NvidiaHealth Nvidia, DisplayStatus? Display, UserSettings Settings);

public sealed record Check(string Level, string Item, string Detail, string? Fix);

public sealed record GameReport(ulong AppId, string Name, bool NativeLinux, string? ProtondbTier,
    ulong? ProtondbReports, string? AnticheatStatus, List<string> Anticheats, string Verdict,
    string VerdictLabel, string ProtondbUrl);

public sealed class AliveIdException(string message) : Exception(message);

/// <summary>
/// Talks to the Rust core through the `aliveid` CLI's --json output.
/// The CLI owns all hardware and D-Bus logic; this app only presents it.
/// </summary>
public static class AliveIdCli
{
    static readonly JsonSerializerOptions Json = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
        NumberHandling = JsonNumberHandling.AllowReadingFromString,
    };

    /// ALIVEID_CLI → `aliveid` on PATH → the workspace debug build (for development).
    public static string Executable { get; } = Locate();

    static string Locate()
    {
        var env = Environment.GetEnvironmentVariable("ALIVEID_CLI");
        if (!string.IsNullOrEmpty(env)) return env;
        foreach (var dir in (Environment.GetEnvironmentVariable("PATH") ?? "").Split(':'))
        {
            var p = Path.Combine(dir, "aliveid");
            if (File.Exists(p)) return p;
        }
        var dev = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "../../../../../target/debug/aliveid"));
        return File.Exists(dev) ? dev : "aliveid";
    }

    static async Task<string> RunRaw(params string[] args)
    {
        var psi = new ProcessStartInfo(Executable)
        {
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            UseShellExecute = false,
        };
        psi.ArgumentList.Add("--json");
        foreach (var a in args) psi.ArgumentList.Add(a);

        using var proc = Process.Start(psi) ?? throw new AliveIdException("aliveid를 실행할 수 없어요");
        var stdout = proc.StandardOutput.ReadToEndAsync();
        var stderr = proc.StandardError.ReadToEndAsync();
        await proc.WaitForExitAsync();
        var output = await stdout;

        // doctor exits 2 when a check fails but still prints the report
        if (proc.ExitCode != 0 && !(proc.ExitCode == 2 && args is ["doctor"]))
        {
            string msg;
            try { msg = JsonDocument.Parse(output).RootElement.GetProperty("error").GetString() ?? ""; }
            catch (Exception) { msg = (await stderr).Trim(); }
            throw new AliveIdException(string.IsNullOrEmpty(msg) ? $"aliveid {string.Join(' ', args)} 실패" : msg);
        }
        return output;
    }

    static async Task<T> Run<T>(params string[] args) =>
        JsonSerializer.Deserialize<T>(await RunRaw(args), Json)
        ?? throw new AliveIdException("aliveid 응답을 읽지 못했어요");

    public static Task<Status> GetStatus() => Run<Status>("status");
    public static Task<List<Check>> Doctor() => Run<List<Check>>("doctor");
    public static Task<List<GameReport>> GameCheck(string query) => Run<List<GameReport>>("game-check", "--limit", "5", query);
    public static Task<UserSettings> SetConfig(string key, string value) => Run<UserSettings>("config", "set", key, value);
    public static Task SetMode(string mode) => RunRaw("mode", mode);
    public static Task SetChargeLimit(bool on) => RunRaw("charge-limit", on ? "on" : "off");
    public static Task NvidiaFix() => RunRaw("nvidia-fix");
}
