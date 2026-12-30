# The pictures of Search and the Notch on the real screen: your own file, a file that is gone,
# the wallpaper of the desktop, and what they cost in memory. No mouse, about 50 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
function Sheet($name, $col) { $b = New-Object Drawing.Bitmap 1600, 900; $g = [Drawing.Graphics]::FromImage($b); $g.Clear($col); $g.Dispose(); $f = "$Out\$name"; $b.Save($f, [Drawing.Imaging.ImageFormat]::Png); $b.Dispose(); $f }
function Seen($x, $y) { $b = New-Object Drawing.Bitmap 1, 1; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size); $c = $b.GetPixel(0, 0); $g.Dispose(); $b.Dispose(); $c }
function Pic($field, $v) { & $Exe --cmd ("set $field " + (($v | ConvertTo-Json -Compress) -replace '"', '\"')) | Out-Null }
function Pop { param($cmd) Cmd $cmd; Start-Sleep -Milliseconds 900 }
function Mem { Start-Sleep 2; $lk.Refresh(); [int]($lk.PrivateMemorySize64 / 1MB) }
$red = Sheet 'merah.png' ([Drawing.Color]::FromArgb(220, 40, 40)); $blue = Sheet 'biru.png' ([Drawing.Color]::FromArgb(40, 80, 220))
$base = @{ on = $true; file = $red; own = $red; layout = 'side'; opacity = 100; blur = 0; zoom = 100; x = 50; y = 50; bar = $false }
function With($h) { $n = $base.Clone(); $h.GetEnumerator() | % { $n[$_.Key] = $_.Value }; $n }
# points of the screen in the middle of the picture: beside the list, on top of the Notch panel
$w = [int](Get-CimInstance Win32_VideoController | ? CurrentHorizontalResolution | select -First 1).CurrentHorizontalResolution; $k = 1.25; $sx = [int]($w / 2 + (330 + 118 - 100) * $k); $sy = [int](380 * $k); $nx = [int]($w / 2); $ny = [int](105 * $k)
Begin '{"onboarded":true,"hide_taskbar":false,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notch_visibility":"always_show","notif_panel_open":false,"notifications":false,"show_music":false,"color_mode":"dark","search_pic":{"on":false},"notch_pic":{"on":false}}'
try {
  $m0 = Mem
  Pic 'search_pic' $base; Pic 'notch_pic' (With @{ file = $blue; layout = 'cover' }); $m1 = Mem
  Check 'two pictures cost less than 40 MB' ($m1 - $m0 -lt 40) "$m0 MB without, $m1 MB with"
  Pop 'search'; [W]::Screen(0, 0, $w, 900, "$Out\cari.png"); $c = Seen $sx $sy; Check 'your own picture stands beside the results' ($c.R -gt 180 -and $c.B -lt 80) "$c"
  Pic 'search_pic' (With @{ opacity = 40 }); Start-Sleep -Milliseconds 500; $c = Seen $sx $sy; Check 'opacity counts at once' ($c.R -gt 60 -and $c.R -lt 130) "$c"
  2..20 | % { Pic 'search_pic' (With @{ blur = 2 * $_ }) }; Start-Sleep -Milliseconds 1500; $c = Seen $sx $sy; Check 'nineteen steps of blur in a row, and the picture is there' ($c.R -gt 180) "$c"
  Pic 'search_pic' (With @{ file = "$Out\hilang.png" }); Start-Sleep -Milliseconds 700; $a = Seen ([int]($w / 2 + 320 * $k)) $sy; $c = Seen ([int]($w / 2 + 420 * $k)) $sy; Check 'a file that is gone leaves no empty room' ($a.R + $a.G + $a.B -lt 150 -and "$c" -ne "$a") "in $a, beside $c"
  Pic 'search_pic' (With @{ file = '@wallpaper' }); Start-Sleep -Milliseconds 1200; $c = Seen $sx $sy; Check 'the wallpaper as the picture' ($c.R + $c.G + $c.B -gt 20) "$c"
  Pic 'search_pic' (With @{ layout = 'cover' }); Start-Sleep -Milliseconds 700; $c = Seen ([int]($w / 2)) ([int](140 * $k)); Check 'cover: above the list' ($c.R -gt 150) "$c"
  Cmd 'search'; Start-Sleep -Milliseconds 700
  Pop 'control_center'; $c = Seen ($nx + 130) $ny; Check 'the Control Center has its own' ($c.B -gt 170 -and $c.R -lt 90) "$c"; [W]::Screen(0, 0, $w, 900, "$Out\panel.png")
  Pop 'control_center'; $c = Seen ($nx) 3; Check 'the closed bar stays plain' ($c.B -lt 60) "$c"
  Pic 'notch_pic' (With @{ file = $blue; layout = 'cover'; bar = $true }); Start-Sleep -Milliseconds 700; $c = Seen ($nx) 3; Check 'until it is asked to show it too' ($c.B -gt 60) "$c"
  Pic 'search_pic' (With @{ on = $false }); Pic 'notch_pic' (With @{ on = $false }); $m2 = Mem; "     $m2 MB after they are off"
} catch { "$_ $($_.ScriptStackTrace)" } finally { Finish }
