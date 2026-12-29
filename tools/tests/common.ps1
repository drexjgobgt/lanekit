# Helpers for the live tests. Expects $Exe and $Out.
Add-Type 'using System.Runtime.InteropServices;public class WP{[DllImport("user32",CharSet=CharSet.Unicode)]public static extern bool SystemParametersInfo(uint a,uint b,string c,uint f);}'
$ErrorActionPreference = 'Stop'
$script:res = @()
function Check($n, $ok, $d = '') { if ($lk -and $lk.HasExited -and $n -notmatch 'force') { $ok = $false; $d = "$d SHELL DIED exit=$($lk.ExitCode)" }; $script:res += [pscustomobject]@{ ok = [bool]$ok; test = $n; detail = "$d" }; "{0} {1} {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $n, $d }
function Cmd($c) { & $Exe --cmd $c | Out-Null }
function State { $f = "$Out\state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "state $f"; for ($i = 0; $i -lt 60; $i++) { if (Test-Path $f) { try { $j = Get-Content $f -Raw | ConvertFrom-Json; if ($j) { return $j } } catch {} }; Start-Sleep -Milliseconds 25 } }
function Until($sb, $ms = 2500) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { if (& $sb) { return $true }; Start-Sleep -Milliseconds 25 }; return $false }
function Frame($h) { $r = New-Object W+R; [void][W]::DwmGetWindowAttribute($h, 9, [ref]$r, 16); "$($r.l),$($r.t),$($r.r),$($r.b)" }
function Near($h, $e, $tol = 2) { $a = (Frame $h).Split(','); for ($i = 0; $i -lt 4; $i++) { if ([Math]::Abs([int]$a[$i] - $e[$i]) -gt $tol) { return $false } }; $true }
function Fg { [W]::GetForegroundWindow() }
function Keys([byte[]]$v) { if ((Fg) -notin $A, $B, $C) { return }; Raw $v }
function Raw([byte[]]$v) { foreach ($k in $v) { [W]::Down($k); Start-Sleep -Milliseconds 12 }; [array]::Reverse($v); foreach ($k in $v) { [W]::Up($k); Start-Sleep -Milliseconds 12 } }
function Focus($h) { Cmd "focus $h"; [void](Until { (Fg) -eq $h } 1500) }
function Begin($config) {
  New-Item -ItemType Directory -Force "$Out\LaneKit" | Out-Null
  $env:LANEKIT_HOME = $Out; $env:LANEKIT_TEST_TITLE = 'LKTEST'; $env:LANEKIT_FX = '1'
  Remove-Item "$Out\LaneKit\*" -Recurse -Force -ErrorAction SilentlyContinue
  if ($env:LANEKIT_ICONS) { New-Item -ItemType Directory -Force "$Out\LaneKit" | Out-Null; Copy-Item $env:LANEKIT_ICONS "$Out\LaneKit\icons.bin" } # films: the second use, not the first
  $config | Out-File "$Out\LaneKit\config.json" -Encoding ascii
  $script:win = Start-Process powershell -ArgumentList "-NoProfile -File `"$PSScriptRoot\windows.ps1`" -Secs $(if ($WinSecs) { $WinSecs } else { 110 })" -WindowStyle Hidden -PassThru
$old = New-Object Drawing.Point; [void][W]::GetCursorPos([ref]$old); $script:old = $old
$script:user = Fg
  [void](Until { ([W]::List($win.Id) | ? { $_ -match 'True.*LKTEST' }).Count -eq 3 } 8000)
  $h = @{}; [W]::List($win.Id) | ? { $_ -match 'LKTEST' } | % { $p = $_.Split('|'); $h[$p[-1]] = [IntPtr][int64]$p[0] }
  $script:A = $h['LKTEST-A']; $script:B = $h['LKTEST-B']; $script:C = $h['LKTEST-C']
  $script:lk = Start-Process $Exe -PassThru -RedirectStandardError "$Out\err.txt" -WindowStyle Normal; $null = $lk.Handle
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $ok = Until { $s = State; $s -and $s.windows.Count -eq 3 -and $s.dock.rest[2] -gt 0 } 8000
  Check 'start: shell answers and sees the 3 test windows' $ok "$($sw.ElapsedMilliseconds) ms"
}
function Finish {
foreach ($k in 0xA4, 0x5B, 0x10, 0x11, 9) { [W]::Up($k) }
  if ($lk -and -not $lk.HasExited) { Cmd 'quit'; if (-not $lk.WaitForExit(3000)) { Stop-Process -Id $lk.Id -Force } }
  Stop-Process -Id $win.Id -Force -ErrorAction SilentlyContinue
  [W]::SetCursorPos($old.X, $old.Y) | Out-Null; [void][W]::SetForegroundWindow($user)
  $script:res | ConvertTo-Json | Out-File "$Out\results.json" -Encoding utf8
  "$(($script:res | ? ok).Count)/$($script:res.Count) passed"
}
