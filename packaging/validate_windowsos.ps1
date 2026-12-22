# Run on a Windows desktop with the build toolchain already on PATH.
[CmdletBinding()]
param([string]$OutputRoot = [IO.Path]::GetTempPath())
$ErrorActionPreference = 'Stop'
$dir = Join-Path $OutputRoot ("windowsos-qa-" + [guid]::NewGuid().ToString('N').Substring(0,10))
$vars = 'APPDATA','LOCALAPPDATA','ARCDOCK_ISLAND_FIXTURE','ARCDOCK_ISLAND_PREVIEW','WINDOWSOS_WEB_TEST','WINDOWSOS_TEST_PHOTO','WINDOWSOS_ALBUM','WINDOWSOS_LAYOUT_FRAME','ARCDOCK_SETTINGS_PREVIEW'
$before = @{}
foreach ($key in $vars) { $before[$key] = [Environment]::GetEnvironmentVariable($key) }

# These tests write local calendars, pins and widget positions. Use a fresh root
# for every run and preserve the individual profile names checked by each test.
$cases = [ordered]@{
    'companion_smoke' = 'studio-profile'
    'independent_windowsos_menu' = 'menu-test'
    'live_desktop_and_game' = 'windowsos-widget-test'
    'focus_daily_summary' = 'focus-test-profile'
    'settings_pages_remain_separate_when_resized' = 'arc-settings-test-profile'
    'moves_task_to_waiting_lane_and_persists_it' = 'arc-widgets-test-profile'
    'bar_click_opens_island_and_accepts_windows_file_drop' = 'arc-island-test-profile'
    'each_physical_monitor_accepts_a_borderless_window' = 'game-check'
    'refresh_and_disconnect' = 'calendar-sync-test'
    'repeat_editor_and_export' = 'repeat-test'
    'creates_and_reschedules_local_events' = 'arc-agenda-test-profile'
    'explorer_pins_survive_grouping_and_ungrouping' = 'windowsos-dock-test-profile'
    'profile_dock' = 'dock-profile'
}
Push-Location (Join-Path $PSScriptRoot '..')
try {
    Write-Output "QA $dir"
    foreach ($key in $vars) { Remove-Item -LiteralPath "Env:$key" -ErrorAction SilentlyContinue }
    $env:LOCALAPPDATA = Join-Path $dir 'local'
    $env:APPDATA = Join-Path $dir 'unit'
    New-Item -ItemType Directory -Path $env:APPDATA,$env:LOCALAPPDATA -Force | Out-Null
    $env:ARCDOCK_ISLAND_FIXTURE = Join-Path $dir 'exemplo.txt'
    $env:ARCDOCK_ISLAND_PREVIEW = Join-Path $dir 'ilha.bgra'
    'WindowsOS' | Set-Content -LiteralPath $env:ARCDOCK_ISLAND_FIXTURE
    cargo test --locked --offline *> "$dir\unit.log"
    if ($LASTEXITCODE -ne 0) { throw "Falha nos testes. Veja $dir\unit.log" }
    (Select-String 'test result:' "$dir\unit.log").Line
    $failed = @()
    foreach ($name in $cases.Keys) {
        $env:APPDATA = Join-Path $dir $cases[$name]
        New-Item -ItemType Directory -Path $env:APPDATA -Force | Out-Null
        cargo test --locked --offline $name -- --ignored --nocapture --test-threads=1 *> "$dir\$name.log"
        if ($LASTEXITCODE -ne 0 -or !(Select-String -SimpleMatch 'test result: ok. 1 passed' "$dir\$name.log")) {
            $failed += $name
        }
        Write-Output "$name $((Select-String 'test result:' "$dir\$name.log").Line)"
    }
    if ($failed.Count) { throw "Falhas em $($failed -join ', '). Consulte $dir." }
} finally {
    foreach ($key in $vars) {
        if ($null -eq $before[$key]) { Remove-Item -LiteralPath "Env:$key" -ErrorAction SilentlyContinue }
        else { [Environment]::SetEnvironmentVariable($key,$before[$key]) }
    }
    Pop-Location
}
