# Drives the real LaneKit against three test windows and checks Win32 afterwards.
# usage: live.ps1 -Exe <lanekit.exe> -Out <folder>   (about 45 s; uses the keyboard on test windows only)
param([string]$Exe, [string]$Out, [string]$Only = '')
. "$PSScriptRoot\..\win.ps1"
. "$PSScriptRoot\common.ps1"
Begin '{"onboarded":true,"hide_taskbar":false,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"plugin_clipboard":true}'
$sw = [Diagnostics.Stopwatch]::StartNew()
try {
  Start-Sleep -Milliseconds 700
  [W]::Screen(0, 0, 1920, 1080, "$Out\desktop.png")

  if (!$Only -or $Only -match 'win') {
  Focus $A; Check 'focus <hwnd> brings a window to the front' ((Fg) -eq $A)

  $s = State
  # ---- snap with the real keys (Win+arrow)
  Keys 0x5B, 0x25; Start-Sleep -Milliseconds 500; $l = Frame $A
  Keys 0x5B, 0x27; Start-Sleep -Milliseconds 1100; $r1 = Frame $A
  Keys 0x5B, 0x26; Start-Sleep -Milliseconds 1100; $u = Frame $A
  Cmd 'snap_left'; Start-Sleep -Milliseconds 1100; $l2 = Frame $A
  $L = $l2.Split(',') | % { [int]$_ }
  Check 'Win+Left: left half, padding 36/8/8 px like the original' ($L[0] -eq 8 -and $L[1] -eq 36 -and [Math]::Abs($L[2] - 956) -le 2) $l2
  Check 'Win+Left / Win+Right / Win+Up give 3 places' ((@($l, $r1, $u) | sort -Unique).Count -eq 3) "$l | $r1 | $u"
  Cmd 'snap_right'; Start-Sleep -Milliseconds 500; Cmd 'snap_right'; Start-Sleep -Milliseconds 500; $R = (Frame $A).Split(',') | % { [int]$_ }
  Check 'Win+Right: gap between halves is 8 px like the original' ([Math]::Abs($R[0] - $L[2] - 8) -le 1 -and $R[2] -eq 1912) "$($L[2]) -> $($R[0])"
  # ---- desktops
  Focus $B
  Cmd 'move 2'; Start-Sleep -Milliseconds 300
  $s = State; $w = $s.windows | ? { $_.title -eq 'LKTEST-B' }
  Check 'move 2: window goes to desktop 2 and leaves the screen' ($w.desktop -eq 2 -and -not [W]::IsWindowVisible($B)) "desktop $($w.desktop), now on $($s.desktop)"
  Cmd 'goto 2'; $ok = Until { [W]::IsWindowVisible($B) -and -not [W]::IsWindowVisible($A) } 
  Check 'goto 2: B appears, A and C hide' ($ok -and -not [W]::IsWindowVisible($C))
  Start-Sleep -Milliseconds 500
  Check 'desktop 2 remembers its window' ((Fg) -eq $B)
  Focus $B; Keys 0xA4, 0x41
  Check 'Alt+A: back to desktop 1' (Until { [W]::IsWindowVisible($A) -and -not [W]::IsWindowVisible($B) })
  Start-Sleep -Milliseconds 500
  Focus $C; Keys 0xA4, 0x53
  Check 'Alt+S: next desktop' (Until { [W]::IsWindowVisible($B) -and -not [W]::IsWindowVisible($A) })
  Start-Sleep -Milliseconds 500
  Cmd 'goto 1'; [void](Until { [W]::IsWindowVisible($A) }); Start-Sleep -Milliseconds 450
  # ---- minimise and back
  Focus $C; Keys 0xA4, 0x4D
  Check 'Alt+M: minimise (genie)' (Until { [W]::IsIconic($C) })
  Start-Sleep -Milliseconds 400
  Focus $C; Check 'focus brings a minimised window back' (-not [W]::IsIconic($C) -and (Fg) -eq $C)
  Start-Sleep -Milliseconds 400
  # ---- Alt+Tab
  Focus $A; Focus $C
  [W]::Down(0xA4); Start-Sleep -Milliseconds 40; [W]::Down(9); [W]::Up(9); Start-Sleep -Milliseconds 350
  $s = State; [W]::Screen(0, 0, 1920, 1080, "$Out\switcher.png"); [W]::Up(0xA4)
  Check 'Alt+Tab shows the switcher' ($s.overlay -match 'Switcher') $s.overlay
  Check 'letting Alt go picks the previous window' (Until { (Fg) -eq $A }) (Fg)
  }
  if (!$Only -or $Only -match 'surf') {
  $s = State; "fx_ms: $($s.fx_ms | ConvertTo-Json -Compress -Depth 4)"
  # ---- surfaces: open, take the keyboard, Esc closes, focus returns
  foreach ($o in @('mission', 'Mission'), @('search', 'Search'), @('app_grid', 'Apps'), @('cheat_sheet', 'Cheat'), @('clipboard', 'Clip'), @('wall_picker', 'Wall'), @('run', 'Run')) {
    Focus $A; Cmd $o[0]; $ok = Until { $s = State; "$($s.overlay) $($s.notch.page)" -match $o[1] }; Start-Sleep -Milliseconds 350
    $f = Fg; $mine = [W]::List($lk.Id) | ? { $_.StartsWith("$f|") }
    [W]::Screen(0, 0, 1920, 1080, "$Out\$($o[0]).png")
    if ($mine) { Raw 0x1B } else { Cmd 'escape' }
    $closed = Until { $s = State; -not $s.overlay -and -not $s.notch.panel }; $back = Until { (Fg) -eq $A } 1200
    Check "$($o[0]): opens, has keyboard, Esc closes, focus returns" ($ok -and $mine -and $closed -and $back) "open=$ok kbd=$([bool]$mine) closed=$closed back=$back"
  }
  # ---- typing in search really starts something
  Focus $A; Cmd 'search'; [void](Until { (State).overlay }); Start-Sleep -Milliseconds 300
  if ([W]::List($lk.Id) | ? { $_.StartsWith("$(Fg)|") }) { Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.SendKeys]::SendWait('LKTEST-C'); Start-Sleep -Milliseconds 350; [W]::Screen(0, 0, 1920, 1080, "$Out\search_typed.png"); Raw 0x0D }
  Check 'search: type a window name, Enter goes to it' (Until { (Fg) -eq $C })
  }
  if (!$Only -or $Only -match 'bars') {
  # ---- Smart Dodge
  Focus $C; [W]::SetCursorPos(960, 500) | Out-Null
  [void][W]::SetWindowPos($A, [IntPtr]::Zero, 100, 100, 500, 400, 0x14); [void][W]::SetWindowPos($C, [IntPtr]::Zero, 700, 150, 600, 400, 0x14)
  Check 'Smart Dodge: Dock shows on a free desktop' (Until { (State).dock.show } 3000)
  $s = State
  $d = $s.dock.rest
  [void][W]::SetWindowPos($C, [IntPtr]::Zero, $d[0], $d[1] - 300, 700, 350, 0x14)
  Check 'Smart Dodge: Dock steps aside for a window' (Until { -not (State).dock.show } 3000)
  [W]::SetCursorPos(960, 1079) | Out-Null
  Check 'pointer at the edge brings the Dock back' (Until { (State).dock.show } 3000)
  [W]::SetCursorPos(960, 500) | Out-Null
  # ---- the rest
  Cmd 'control_center'; Check 'Control Center opens' (Until { (State).notch.panel }); Start-Sleep -Milliseconds 400; [W]::Screen(0, 0, 1920, 1080, "$Out\panel.png"); Cmd 'control_center'
  Cmd 'settings'; Check 'Settings opens' (Until { [W]::List($lk.Id) -match 'True.*LaneKit Settings' }); Start-Sleep -Milliseconds 500; [W]::Screen(0, 0, 1920, 1080, "$Out\settings.png")
  $s = State; "fx_ms: $($s.fx_ms | ConvertTo-Json -Compress)"; "logs: $($s.logs -join ' ; ')"
  }
  if (!$Only -or $Only -match 'crash') {
  # ---- crash: hidden windows must come back
  Focus $A; Cmd 'goto 3'; [void](Until { -not [W]::IsWindowVisible($A) }); Start-Sleep -Milliseconds 500
  Stop-Process -Id $lk.Id -Force -ErrorAction SilentlyContinue
  $sw.Restart(); $ok = Until { [W]::IsWindowVisible($A) -and [W]::IsWindowVisible($B) -and [W]::IsWindowVisible($C) } 5000
  Check 'force-kill: every hidden window is back' $ok "$($sw.ElapsedMilliseconds) ms"
  }
} finally { Finish }
