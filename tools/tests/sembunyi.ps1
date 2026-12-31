# Does the Dock hide only for a window that really lies over it? Needs no mouse. -Real looks at the
# windows that are open on this PC now and names the one that keeps the Dock away.
param([string]$Exe, [string]$Out, [switch]$Real)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Ly{[DllImport("user32")]public static extern int GetWindowLong(IntPtr h,int i);[DllImport("user32")]public static extern int SetWindowLong(IntPtr h,int i,int v);[DllImport("user32")]public static extern bool SetLayeredWindowAttributes(IntPtr h,uint k,byte a,uint f);
public static void Set(IntPtr h,int bits,byte a){int e=GetWindowLong(h,-20)&~0x80020;SetWindowLong(h,-20,e|bits);if((bits&0x80000)!=0)SetLayeredWindowAttributes(h,0,a,2);}}'
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"smart_dodge","notch_visibility":"smart_dodge","notifications":false,"show_music":false,"language":"id"}'
function At($h, $x, $y, $w, $t) { [void][W]::SetWindowPos($h, [IntPtr]::Zero, $x, $y, $w, $t, 0x14) }
# what the Dock does once it has had time, and through whom
function Dock($want) { [void](Until { (State).dock.show -eq $want } 2500); Start-Sleep -Milliseconds 500; $s = (State).dock; $script:by = $s.by; $s.show }
try {
  if ($Real) { Cmd 'quit'; [void]$lk.WaitForExit(4000); $env:LANEKIT_TEST_TITLE = $null; $script:lk = Start-Process $Exe -PassThru; $null = $lk.Handle; Start-Sleep 5
    $s = State; "Dock shown: $($s.dock.show), place $($s.dock.rest -join ',')"; $s.windows | ? { -not $_.minimized } | % { "  $(if ($_.hwnd -eq $s.dock.by) { '>' } else { ' ' }) $($_.frame -join ',')  $($_.title)" } }
  else {
    [W]::SetCursorPos(960, 500) | Out-Null; foreach ($h in $B, $C) { At $h 300 200 600 400 }; At $A 400 200 600 400
    Check 'nothing over it: the Dock is there' ((Dock $true) -and $by -eq 0)
    $r = (State).dock.rest; At $A 700 600 600 480; $d = Dock $false; Check 'a window over it: gone, and it says which' (-not $d -and $by -eq [int64]$A) "by $by"
    Check 'the messages name it too' ([bool]((State).logs | ? { $_ -match 'Dock: LKTEST-A' }))
    At $A 700 200 600 ($r[1] - 201); Check 'the same window ends just above it: back' (Dock $true)
    [void][W]::PostMessage($A, 0x112, [IntPtr]0xF030, [IntPtr]::Zero); $a1 = Dock $false; [void][W]::PostMessage($A, 0x112, [IntPtr]0xF120, [IntPtr]::Zero); $a2 = Dock $true; Check 'maximized: gone, restored: back' (-not $a1 -and $a2) "$a1 $a2"
    At $A 700 600 600 480; [void](Dock $false); [void][W]::PostMessage($A, 0x112, [IntPtr]0xF020, [IntPtr]::Zero); Check 'minimized: back' (Dock $true); [void][W]::PostMessage($A, 0x112, [IntPtr]0xF120, [IntPtr]::Zero); Check 'and up again over it: gone' (-not (Dock $false))
    [Ly]::Set($A, 0x80000, 0); Check 'a window nobody can see does not push it away' (Dock $true) "by $by"
    [Ly]::Set($A, 0x80020, 200); Check 'nor a layer that lets clicks through' (Dock $true) "by $by"
    [Ly]::Set($A, 0x80000, 140); Check 'half transparent still does' (-not (Dock $false)) "by $by"
    [Ly]::Set($A, 0, 255); At $A 400 200 600 400; [void](Dock $true); $n = @((State).logs | ? { $_ -match 'Dock:' }).Count; Start-Sleep 5; Check 'left alone it stays' ((State).dock.show -and @((State).logs | ? { $_ -match 'Dock:' }).Count -eq $n)
  }
} catch { "$_ $($_.ScriptStackTrace)" } finally { Finish }
