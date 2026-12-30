# Live test of the features added after the Pro trial audit. Needs SnapyLane closed. About 25 seconds.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane -ErrorAction SilentlyContinue) { throw 'SnapyLane is running' }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class TX{[DllImport("user32",CharSet=CharSet.Unicode)]public static extern int SendMessage(IntPtr h,uint m,int w,StringBuilder l);[DllImport("user32")]public static extern IntPtr GetWindow(IntPtr h,uint c);public static string Edit(IntPtr f){for(var c=GetWindow(f,5);c!=IntPtr.Zero;c=GetWindow(c,2)){var s=new StringBuilder(200);SendMessage(c,0xD,200,s);if(s.Length>0)return s.ToString();}return "";}}'
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false}'
try {
  Start-Sleep -Milliseconds 2500
  $s = State; Check 'Windows lets the notification list be read' $s.notes_ok "$($s.notes) items"
  Focus $A; Keys 0xA4, 0x4E; Check 'Alt+N opens the panel with notifications' (Until { $x = State; $x.notch.panel -and -not $x.notch.page })
  [W]::Move(960, 300); Start-Sleep -Milliseconds 900; [W]::Screen(280, 0, 1360, 700, "$Out\panel.png")
  $r = (State).notch.live; Check 'panel has the measured size' ([Math]::Abs($r[2] - $r[0] - 1371) -le 4 -and $r[3] -ge 800) ($r -join ',')
  Keys 0xA4, 0x42; Check 'Alt+B closes it' (Until { -not (State).notch.panel })
  # macro: text and keys land in the test window's own text box
  Focus $A; Cmd 'launch keys: \"halo, dunia\", 50ms, Shift+1' # PowerShell 5 eats bare quotes
  Check 'macro types text and keys' (Until { [TX]::Edit($A) -eq 'halo, dunia!' }) ([TX]::Edit($A))
  # keyboard switch with and without animation
  Focus $A; Keys 0xA4, 0x53; [void](Until { -not [W]::IsWindowVisible($A) }); Start-Sleep -Milliseconds 600; $n = @((State).fx_ms).Count
  Check 'normal switch is animated' ($n -gt 10) "$n frames"; Cmd 'goto 1'; [void](Until { [W]::IsWindowVisible($A) }); Start-Sleep -Milliseconds 600
  Cmd 'set shortcut_instant_switch true'; Start-Sleep -Milliseconds 300; $n = (@((State).fx_ms) -join ','); Focus $A
  Keys 0xA4, 0x53; $ok = Until { -not [W]::IsWindowVisible($A) }; Start-Sleep -Milliseconds 500
  Check 'instant switch plays no animation' ($ok -and (@((State).fx_ms) -join ',') -eq $n); Cmd 'goto 1'; [void](Until { [W]::IsWindowVisible($A) }); Start-Sleep -Milliseconds 600
  # closing plays the shrink and leaves nothing on screen
  Cmd "close $C"; $ok = Until { -not [W]::IsWindowVisible($C) }; Start-Sleep -Milliseconds 500; $s = State
  Check 'close animation plays and clears the screen' ($ok -and -not $s.placed -and @($s.fx_ms)[-1] -lt 260) "$(@($s.fx_ms).Count) frames, $([int]@($s.fx_ms)[-1]) ms"
  Cmd 'set mission_all_desktops true'; Focus $A; Cmd 'mission'; [void](Until { (State).overlay }); Start-Sleep -Milliseconds 500; [W]::Screen(0, 0, 1920, 1080, "$Out\mission_all.png"); Cmd 'escape'
  Check 'Mission Control closes' (Until { -not (State).overlay })
} finally { Finish }
