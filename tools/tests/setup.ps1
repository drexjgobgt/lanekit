# Installs LaneKit-Setup.exe silently into an empty folder, runs it, installs over the running
# copy, and removes it. Your own "start at sign-in" entry is put back. About 40 s, no mouse.
param([string]$Exe, [string]$Out)
if (Get-Process lanekit, snapylane -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
$dir = "$Out\installed"; $home2 = "$Out\home"; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$menu = [Environment]::GetFolderPath('Programs') + '\LaneKit.lnk'
$keys = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0D1B5C-3B0A-4C57-9E43-1F4B7A2C8D90}_is1'
if ((Test-Path $dir) -or (Test-Path $keys) -or (Test-Path $menu)) { 'STOP LaneKit is installed here already'; return }
$own = (Get-ItemProperty $run).LaneKit
$ok = 0; $n = 0
function Check($t, $r, $d = '') { $script:n++; if ($r) { $script:ok++ }; "$(if ($r) { 'PASS' } else { 'FAIL' }) $t $d" }
function Setup($f, $a) { $p = Start-Process $f -ArgumentList $a -PassThru; $null = $p.Handle; if (-not $p.WaitForExit(60000)) { $p.Kill(); return -1 }; $p.ExitCode }
function Bar { Add-Type -Name B -Namespace T -MemberDefinition '[DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string a,string b);[DllImport("user32")]public static extern bool IsWindowVisible(IntPtr h);' -ErrorAction SilentlyContinue; [T.B]::IsWindowVisible([T.B]::FindWindow('Shell_TrayWnd', $null)) }
$env:LANEKIT_HOME = $home2; New-Item -ItemType Directory -Force "$home2\LaneKit" | Out-Null
'{"onboarded":true,"language":"en","hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notifications":false}' | Out-File "$home2\LaneKit\config.json" -Encoding ascii
try {
  $c = Setup $Exe "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$dir`" /TASKS=`"startup`" /LOG=`"$Out\in.log`""
  Check 'installs without admin rights' ($c -eq 0 -and (Test-Path "$dir\lanekit.exe")) "exit $c"
  Check 'the 20 paintings are beside it' (@(Get-ChildItem "$dir\wallpapers\*.jpg" -ErrorAction SilentlyContinue).Count -eq 20)
  Check 'Start menu and list of apps' ((Test-Path $menu) -and (Test-Path $keys))
  Check 'starts at sign-in' ((Get-ItemProperty $run).LaneKit -eq "`"$dir\lanekit.exe`"")
  Start-Process "$dir\lanekit.exe"; Start-Sleep 3
  Check 'the installed program runs' (@(Get-Process lanekit -ErrorAction SilentlyContinue | ? Path -eq "$dir\lanekit.exe").Count -eq 2)
  $c = Setup $Exe "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$dir`" /TASKS=`"startup`" /LOG=`"$Out\again.log`""
  Check 'installs over a running copy, which quits first' ($c -eq 0 -and -not (Get-Process lanekit -ErrorAction SilentlyContinue)) "exit $c"
  Start-Process "$dir\lanekit.exe"; Start-Sleep 3
  $c = Setup "$dir\unins000.exe" "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART"; Start-Sleep 2
  Check 'uninstalls a running copy' ($c -eq 0 -and -not (Get-Process lanekit -ErrorAction SilentlyContinue) -and -not (Test-Path "$dir\lanekit.exe")) "exit $c"
  Check 'nothing left behind' (-not (Test-Path $menu) -and -not (Test-Path $keys) -and -not (Get-ItemProperty $run).LaneKit)
  Check 'the taskbar is back' (Bar)
} finally {
  if (Get-Process lanekit -ErrorAction SilentlyContinue) { if (Test-Path "$dir\lanekit.exe") { & "$dir\lanekit.exe" --cmd quit; Start-Sleep 2 } }
  if ($own) { Set-ItemProperty $run LaneKit $own } else { Remove-ItemProperty $run LaneKit -ErrorAction SilentlyContinue }
  "own sign-in entry: $((Get-ItemProperty $run).LaneKit)"; "$ok/$n passed"
}
