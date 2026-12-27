# Changing your mind half way: every motion is turned round or redirected while it
# runs, and must end where the last command points. Also: a click on a closing panel
# reaches the window under it. -Only turn or -Only click runs half of it: the test
# windows live 110 s. About 60 s each.
param([string]$Exe, [string]$Out, [int]$Rounds = 3, [string]$Only = '')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 8000 } 2000)) { 'STOP the PC is in use'; return }
[G]::Listen()
Begin '{"onboarded":true,"language":"id","hide_taskbar":false,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"animations":"on","reveal_mode":"always","notifications":false}'
function Go($first, $ms, $second) { if ([G]::Person()) { throw 'STOP a person is back' }; [G]::Cmd($first); Start-Sleep -Milliseconds $ms; [G]::Cmd($second) }
function Calm { $script:calm = 0; [void](Until { if ((State).placed) { $script:calm = 0 } else { $script:calm++ }; $script:calm -ge 6 } 3000); $script:calm = 0 }
$c64 = [int64]$C; $cover = [G]::Back()
try {
  if ($Only -ne 'click') {
  foreach ($ms in 90, 170, 260) {
    $bad = 0; 1..$Rounds | % { Focus $C; Go 'minimize' $ms "focus $c64"; Calm; if ([W]::IsIconic($C) -or (Fg) -ne $C) { $bad++ } }; Check "genie turned after $ms ms: the window is back" ($bad -eq 0) "$bad of $Rounds wrong"
    $bad = 0; 1..$Rounds | % { Focus $C; Cmd 'minimize'; [void](Until { [W]::IsIconic($C) }); Calm; Go "focus $c64" $ms 'minimize'; Calm; Start-Sleep -Milliseconds 200; if (![W]::IsIconic($C)) { $bad++ } }; Check "restore turned after $ms ms: the window is away" ($bad -eq 0) "$bad of $Rounds wrong"
    $bad = 0; 1..$Rounds | % { Focus $C; Go 'goto 2' $ms 'goto 1'; Calm; $s = State; if ($s.desktop -ne 1 -or ![W]::IsWindowVisible($C) -or (Fg) -notin $A, $B, $C) { $bad++ } }; Check "slide turned after $ms ms: desktop 1 is back" ($bad -eq 0) "$bad of $Rounds wrong"
    $bad = 0; 1..$Rounds | % { Go 'goto 2' $ms 'goto 3'; Calm; if ((State).desktop -ne 3 -or [W]::IsWindowVisible($C)) { $bad++ }; Cmd 'goto 1'; [void](Until { (State).desktop -eq 1 }); Calm }; Check "slide sent on after $ms ms: desktop 3" ($bad -eq 0) "$bad of $Rounds wrong"
  }
  Focus $C; 'snap_left', 'snap_right' | % { Cmd $_; Start-Sleep -Milliseconds 700 }; $want = (Frame $C).Split(','); $bad = 0
  1..$Rounds | % { Cmd 'snap_left'; Start-Sleep -Milliseconds 700; Cmd 'snap_left'; Start-Sleep -Milliseconds 700; Go 'snap_left' 60 'snap_right'; Start-Sleep -Milliseconds 700; if (!(Near $C $want 3)) { $bad++ } }; Check 'snap redirected on its way ends in the same place' ($bad -eq 0) "$bad of $Rounds wrong, want $want got $(Frame $C)"
  [void][W]::SetWindowPos($C, [IntPtr]::Zero, 500, 280, 700, 440, 0x14); Start-Sleep -Milliseconds 200
  $bad = 0; 1..$Rounds | % { Go 'mission' 200 'escape'; Start-Sleep -Milliseconds 60; Cmd 'mission'; Start-Sleep -Milliseconds 600; $s = State; if (!$s.overlay -or !$s.placed) { $bad++ }; Cmd 'escape'; Calm }; Check 'Mission Control opened again while closing stays open' ($bad -eq 0) "$bad of $Rounds wrong"
  }
  if ($Only -ne 'turn') {
  foreach ($p in 'search', 'mission', 'cheat_sheet') { $bad = 0; 1..$Rounds | % { Focus $A; Focus $C; if ([G]::Root(420, 500) -ne $A) { throw 'the test window is covered: nothing was clicked' }; [W]::SetCursorPos(420, 500) | Out-Null; Cmd $p; Start-Sleep -Milliseconds 500; [G]::Cmd('escape'); Start-Sleep -Milliseconds 45; [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 500; if ((Fg) -ne $A -or (State).placed) { $bad++ } }; Check "click while $p closes reaches the window under it" ($bad -eq 0) "$bad of $Rounds wrong" }
  }
} catch { "$_" } finally { [G]::Drop($cover); Finish }
