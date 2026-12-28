# LaneKit and Windows' own three- and four-finger swipes: off while LaneKit runs, off again when
# something turns them on, off although an old backup lies there, and back as they were at the end.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad'; $names = 'ThreeFingerSlideEnabled', 'FourFingerSlideEnabled'
function Now { ($names | % { $v = (Get-ItemProperty $key).$_; if ($null -eq $v) { 'absent' } else { $v } }) -join ',' }
$start = Now
if ($start -eq '0,0') { 'STOP the swipes of Windows are already off, nothing to compare with'; return }
$cfg = '{"onboarded":true,"hide_taskbar":false,"touchpad_enabled":true,"auto_takeover_windows_gestures":true,"notifications":false,"show_music":false,"language":"en"}'
try {
  Begin $cfg
  Check 'off while LaneKit runs' (Until { (Now) -eq '0,0' } 4000) (Now)
  Set-ItemProperty $key $names[0] 1 -Type DWord
  Check 'turned on by something else, off again' (Until { (Now) -eq '0,0' } 9000) (Now)
  Cmd 'set auto_takeover_windows_gestures false'
  Check 'the switch in Settings gives them back' (Until { (Now) -eq $start } 4000) (Now)
  Cmd 'set auto_takeover_windows_gestures true'; [void](Until { (Now) -eq '0,0' } 4000)
  Cmd 'quit'; [void]$lk.WaitForExit(4000); $script:lk = $null
  Check 'back as they were after quitting' (Until { (Now) -eq $start } 4000) (Now)
  # the backup of a run that never came to its end, and swipes that are on
  "$($names[0])=absent`n$($names[1])=absent" | Out-File "$Out\LaneKit\windows-gestures-backup.txt" -Encoding ascii -NoNewline
  $script:lk = Start-Process $Exe -PassThru; $null = $lk.Handle
  Check 'off although an old backup was there' (Until { (Now) -eq '0,0' } 6000) (Now)
  Stop-Process -Id $lk.Id -Force
  Check 'back as they were after a force close' (Until { (Now) -eq $start } 5000) (Now)
} finally { Finish; "at the end: $(Now) (start: $start)" }
