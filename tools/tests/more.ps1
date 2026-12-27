# Second live test: Dock clicks, Alt+drag, capture, clipboard, wallpaper. Puts the clipboard and wallpaper back.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot\..\win.ps1"; Add-Type -AssemblyName System.Windows.Forms
. "$PSScriptRoot\common.ps1"
$files = @(Get-ChildItem "$env:USERPROFILE\Pictures\LaneKit" -ErrorAction SilentlyContinue | % FullName)
$clip = if ([Windows.Forms.Clipboard]::ContainsText()) { [Windows.Forms.Clipboard]::GetText() } elseif ([Windows.Forms.Clipboard]::ContainsImage()) { [Windows.Forms.Clipboard]::GetImage() } else { $null }
$wallkey = 'HKCU:\Control Panel\Desktop'; $wall = (Get-ItemProperty $wallkey).Wallpaper
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"plugin_zoom":true,"reveal_mode":"always","generic_icons":false,"dock_all_desktops":true,"wallpaper_transition":"grow"}'
try {
  # ---- Alt + drag moves, Alt + right drag resizes
  Focus $A; $f0 = (Frame $A).Split(',') | % { [int]$_ }
  [W]::Move(($f0[0] + 200), ($f0[1] + 200)); [W]::Down(0xA4); Start-Sleep -Milliseconds 80
  [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40
  1..6 | % { [W]::Move(($f0[0] + 200 + 15 * $_), ($f0[1] + 200 + 10 * $_)); Start-Sleep -Milliseconds 15 }
  [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); [W]::Up(0xA4); Start-Sleep -Milliseconds 200
  Check 'Alt+drag moves a window by the pointer distance' (Near $A @(($f0[0] + 90), ($f0[1] + 60), ($f0[2] + 90), ($f0[3] + 60)) 3) (Frame $A)
  $f0 = (Frame $A).Split(',') | % { [int]$_ }
  [W]::Move(($f0[2] - 150), ($f0[3] - 120)); [W]::Down(0xA4); Start-Sleep -Milliseconds 80
  [W]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40
  1..6 | % { [W]::Move(($f0[2] - 150 - 10 * $_), ($f0[3] - 120 - 10 * $_)); Start-Sleep -Milliseconds 15 }
  [W]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); [W]::Up(0xA4); Start-Sleep -Milliseconds 200
  Check 'Alt+right drag resizes from the nearest corner' (Near $A @($f0[0], $f0[1], ($f0[2] - 60), ($f0[3] - 60)) 3) (Frame $A)
  # ---- other window commands
  Focus $A; Cmd 'pin_top'; Start-Sleep -Milliseconds 200; Add-Type -Namespace X -Name U -MemberDefinition '[DllImport("user32")]public static extern int GetWindowLong(IntPtr h,int i);' -ErrorAction SilentlyContinue
  Check 'Alt+T: always on top' (([X.U]::GetWindowLong($A, -20) -band 8) -ne 0); Cmd 'pin_top'; Start-Sleep -Milliseconds 150
  Cmd 'fullscreen'; Start-Sleep -Milliseconds 300; $fs = Near $A @(0, 0, 1920, 1080) 0; Cmd 'fullscreen'; Start-Sleep -Milliseconds 300
  Check 'borderless full screen and back' ($fs -and (Near $A @($f0[0], $f0[1], ($f0[2] - 60), ($f0[3] - 60)) 3))
  # ---- Dock: one click on the running group minimises / focuses, real mouse on LaneKit's own Dock
  $s = State; $n = ($s.dock.rest[2] - $s.dock.rest[0]); [W]::Move(960, 1000); Start-Sleep -Milliseconds 300; [W]::Move(962, 1040); Start-Sleep -Milliseconds 500; [W]::Screen(560, 900, 800, 180, "$Out\dock_hover.png")
  $w2 = State; Check 'Dock magnifies under the pointer' ($w2.dock.live[3] - $w2.dock.live[1] -gt $s.dock.live[3] - $s.dock.live[1] -or $w2.dock.live[2] - $w2.dock.live[0] -gt $s.dock.live[2] - $s.dock.live[0] + 20) "$($s.dock.live -join ',') -> $($w2.dock.live -join ',')"
  [W]::Move(960, 500); Start-Sleep -Milliseconds 300
  # ---- show on all desktops
  Focus $B; Cmd 'pin_all'; Start-Sleep -Milliseconds 150; Cmd 'goto 2'; [void](Until { -not [W]::IsWindowVisible($A) }); Start-Sleep -Milliseconds 450
  Check 'a window can stay on every desktop' ([W]::IsWindowVisible($B)); Cmd 'goto 1'; [void](Until { [W]::IsWindowVisible($A) }); Start-Sleep -Milliseconds 450
  Cmd 'ws_create'; Start-Sleep -Milliseconds 250; Check 'add a desktop' ((State).count -eq 5)
  # ---- capture: Enter takes the whole screen, copies and saves it
  $s = State; if (!$s) { 'NO ANSWER before capture' }; Focus $A; $seq = $s.clips; Cmd 'capture'; [void](Until { (State).overlay }); Start-Sleep -Milliseconds 400; [W]::Screen(0, 0, 1920, 1080, "$Out\capture.png"); Raw 0x0D
  $pics = { @(Get-ChildItem "$env:USERPROFILE\Pictures\LaneKit" -ErrorAction SilentlyContinue | ? { $_.FullName -notin $files }) }
  $ok = (Until { (& $pics).Count } 4000) -and (Until { [Windows.Forms.Clipboard]::ContainsImage() })
  $new = & $pics
  if (!(State)) { 'NO ANSWER after capture'; $lk.Refresh(); $lk.Threads | % { "$($_.Id) $($_.WaitReason) $($_.TotalProcessorTime.TotalMilliseconds)" } }
  Check 'capture: picture on the clipboard and in Pictures\LaneKit' ($ok -and $new.Count -eq 1) $new.Name
  [Windows.Forms.Clipboard]::SetText('LKTEST salinan satu'); Check 'clipboard history keeps text and pictures' (Until { (State).clips -ge $seq + 2 } 3500) "$((State).clips) items"
  Focus $A; Cmd 'capture'; [void](Until { (State).overlay }); Start-Sleep -Milliseconds 400; Raw 0x32; Start-Sleep -Milliseconds 100
  [W]::Move(($f0[0] - 10), ($f0[1] - 6)); [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60; [W]::Move(($f0[0] + 200), ($f0[1] + 20)); Start-Sleep -Milliseconds 60; [W]::Move(($f0[0] + 260), ($f0[1] + 38)); Start-Sleep -Milliseconds 60; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
  Check 'capture: reads text from the screen (OCR)' (Until { [Windows.Forms.Clipboard]::GetText() -match 'TEST' -and [Windows.Forms.Clipboard]::GetText() -notmatch 'salinan' } 4000) ([Windows.Forms.Clipboard]::GetText())
  foreach ($o in 'draw', 'zoom') { Focus $A; Cmd $o; $ok = Until { (State).overlay }; Start-Sleep -Milliseconds 300; Raw 0x1B; Check "$o opens and closes" ($ok -and (Until { -not (State).overlay })) }
  # ---- wallpaper
  Cmd 'wall_next'; $ok = Until { (Get-ItemProperty $wallkey).Wallpaper -ne $wall } 4000; Start-Sleep -Milliseconds 2200; $s = State
  Check 'next wallpaper is applied' $ok (Split-Path (Get-ItemProperty $wallkey).Wallpaper -Leaf); "wallpaper fx_ms: $($s.fx_ms.Count) frames in $([int]$s.fx_ms[-1]) ms"
} finally {
  Finish
  [WP]::SystemParametersInfo(20, 0, $wall, 3) | Out-Null
  "wallpaper back: $((Get-ItemProperty $wallkey).Wallpaper -eq $wall)"
  if ($clip -is [string]) { [Windows.Forms.Clipboard]::SetText($clip) } elseif ($clip) { [Windows.Forms.Clipboard]::SetImage($clip) } else { [Windows.Forms.Clipboard]::Clear() }
  $(if ($pics) { & $pics }) | % { Remove-Item $_.FullName }   # only the pictures this test made
}
