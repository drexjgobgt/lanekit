# A call: a copy of ffmpeg called discordtest.exe uses a microphone (-Mic, best a virtual silent one; what it
# hears goes nowhere) and makes a sound nobody hears. The Notch says so, the panel has the card, and both
# go when it ends, by force too.
param([string]$Exe, [string]$Out, [string]$Mic = 'CABLE Output (VB-Audio Virtual Cable)')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
function Spot($n) { $r = (State).notch.cc.$n; if ($r) { , @([int](($r[0] + $r[2]) / 2), [int](($r[1] + $r[3]) / 2)) } }
function Press($n) { if ([G]::Person()) { throw 'STOP a person is back' }; $p = Spot $n; [W]::SetCursorPos($p[0], $p[1]) | Out-Null; $s = New-Object Text.StringBuilder 200; Start-Sleep -Milliseconds 250; [void][W]::GetWindowText([G]::Root($p[0], $p[1]), $s, 200); if ("$s" -notlike 'LaneKit Notch*') { throw "'$s' is at $n" }; [W]::Click($p[0], $p[1]) }
$fake = "$Out\discordtest.exe"; $src = Get-Item (Get-Command ffmpeg).Source; if ($src.Target) { $src = Get-Item @($src.Target)[0] }; Copy-Item $src.FullName $fake -Force
function Talk { Start-Process $fake -ArgumentList "-loglevel error -f dshow -i audio=`"$Mic`" -t 25 -f null -" -WindowStyle Hidden -PassThru -RedirectStandardError "$Out\fake.txt" }
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"edge_hover","notch_visibility":"always_show","notifications":false,"show_music":false,"language":"id","color_mode":"dark","animations":"on"}'
try {
  Start-Sleep 1; if ($null -ne (State).notch.call) { throw 'STOP somebody is in a real call' }
  $muted = (State).notch.mic
  $rec = Talk; $t = [Diagnostics.Stopwatch]::StartNew(); $ok = Until { $null -ne (State).notch.call } 9000; Check 'Discord on the microphone: the call is seen' $ok "$($t.ElapsedMilliseconds) ms $(Get-Content "$Out\fake.txt" -Raw)"; Check 'the Notch says so' ((State).notch.hud -eq 'Sign') (State).notch.hud
  Cmd 'control_center'; Start-Sleep -Milliseconds 1300; [W]::Screen(200, 0, 1520, 920, "$Out\call.png"); Check 'its card has both buttons' ((Spot 'call-open') -and (Spot 'call-mic'))
  Press 'call-mic'; $ok = Until { (State).notch.mic[0] -ne $muted[0] } 2500; Start-Sleep -Milliseconds 400; Press 'call-mic'; $ok2 = Until { (State).notch.mic[0] -eq $muted[0] } 2500; Check 'its mic button mutes, and gives it back' ($ok -and $ok2) "$muted"; Cmd 'control_center'
  Stop-Process -Id $rec.Id -Force; $t.Restart(); Check 'ended by force: the call ends too' (Until { $null -eq (State).notch.call } 9000) "$($t.ElapsedMilliseconds) ms"
  Cmd 'set call_card false'; $rec = Talk; Start-Sleep 7; Check 'switched off it says nothing' ($null -eq (State).notch.call); Stop-Process -Id $rec.Id -Force
} catch { "$_"; Check 'ran to the end' $false "$_" }
finally { if ($rec) { Stop-Process -Id $rec.Id -Force -ErrorAction SilentlyContinue }; Finish; Start-Sleep -Milliseconds 500; Remove-Item $fake -ErrorAction SilentlyContinue }
