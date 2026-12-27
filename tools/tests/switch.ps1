# Alt+Tab and Win+Tab under every bad circumstance we could think of. -What: a scenario list, "all", "random" or "pixels".
param([string]$Exe, [string]$Out, [string]$What = 'all', [int]$Count = 6, [int]$Seed = 1, [int]$Burn = 0, [string]$Set = '{}', [string]$Tag = 'random')
New-Item -ItemType Directory -Force "$Out\LaneKit" | Out-Null
$sw = "$env:TEMP\lk_switch_$((Get-FileHash "$PSScriptRoot\switch.cs").Hash.Substring(0, 8)).exe"
if (!(Test-Path $sw)) { & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" -nologo -optimize -platform:x64 "-out:$sw" -r:System.Windows.Forms.dll -r:System.Drawing.dll -r:System.Core.dll "$PSScriptRoot\switch.cs" }
if (Get-Process lanekit, SnapyLane -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; exit 4 }
$env:LANEKIT_HOME = $Out; $env:LANEKIT_TEST_TITLE = 'LKTEST'; $env:LANEKIT_FX = '1'; $env:LK_EXE = $Exe
Remove-Item "$Out\LaneKit\*" -Recurse -Force -ErrorAction SilentlyContinue
$c = @{ onboarded = $true; language = "id"; hide_taskbar = $false; touchpad_enabled = $false; auto_takeover_windows_gestures = $false; animations = 'on'; solo_win = 'dock'; notifications = $false }
($Set | ConvertFrom-Json).PSObject.Properties | % { $c[$_.Name] = $_.Value }
$c | ConvertTo-Json | Out-File "$Out\LaneKit\config.json" -Encoding ascii
function Quiet($a) { $i = New-Object Diagnostics.ProcessStartInfo $sw, $a; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; [Diagnostics.Process]::Start($i) }
$win = Quiet 'windows 900'; Start-Sleep -Milliseconds 900
$lk = Start-Process $Exe -PassThru -RedirectStandardError "$Out\err.txt"; Start-Sleep -Milliseconds 3500
if ($What -match 'own') { & $Exe --cmd settings | Out-Null; Start-Sleep -Milliseconds 1200 }
$b = if ($Burn) { Quiet "burn $Burn 900" }
try { & $sw drive $lk.Id $Out $What $Seed $Count $Tag; $code = $LASTEXITCODE; if ($lk.HasExited) { 'FAIL LaneKit died' } }
finally {
  if ($b) { Stop-Process -Id $b.Id -Force -ErrorAction SilentlyContinue }
  & $Exe --cmd "state $Out\state.json" | Out-Null; Start-Sleep -Milliseconds 300
  & $Exe --cmd quit | Out-Null; if (!$lk.WaitForExit(4000)) { 'FAIL LaneKit did not quit'; Stop-Process -Id $lk.Id -Force }
  Stop-Process -Id $win.Id -Force -ErrorAction SilentlyContinue
}
exit $code
