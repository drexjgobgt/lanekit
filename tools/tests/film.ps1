# Films the lower part of the real screen at 60 pictures a second while the Dock is used, for the
# blind comparison. The dot in the corner turns at every mark. About 45 s.
param([string]$Exe, [string]$Out, [string]$Pic, [int]$Takes = 1, [string]$Sweep)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
$apps = [IO.Path]::GetFullPath("$Out\..\apps"); $app = "$apps\lkapp.exe"; $stub = "$apps\lkstub.exe"
$c = @{ onboarded = $true; language = 'en'; color_mode = 'dark'; hide_taskbar = $true; touchpad_enabled = $false; auto_takeover_windows_gestures = $false; animations = 'on'; notch_visibility = 'hidden'; reveal_mode = 'edge_hover'; notifications = $false; show_music = $false
  pinned = @(@{ name = 'Files'; command = '@files' }, @{ name = 'Browser'; command = '@browser' }, @{ name = 'Terminal'; command = '@terminal' }, @{ name = 'Player'; command = $stub }) }
# -Sweep: a file with a path of the pointer in icon steps from the second pin, one value every 10 ms
if ($Sweep) { $c.pinned = @('Ayu','Bima','Citra','Dewi','Eka','Fajar','Gita','Hadi' | % { @{ name = $_; command = "C:\none\$_.exe" } }) }
Begin ($c | ConvertTo-Json -Compress -Depth 4)
$back = [G]::Back($Pic); [G]::Mark = [G]::Dot(); [W]::Move(960, 500); Start-Sleep -Milliseconds 1500
function Film($name, $secs, $at, $acts) {
  if ([G]::Person()) { throw 'STOP a person is back' }
  $i = New-Object Diagnostics.ProcessStartInfo 'ffmpeg', "-v error -y -f lavfi -i ddagrab=framerate=60:draw_mouse=1:video_size=1920x300:offset_y=780,hwdownload,format=bgra -t $secs -c:v libx264 -preset ultrafast -qp 8 -pix_fmt yuv444p `"$Out\$name.mkv`""; $i.UseShellExecute = $false; $i.CreateNoWindow = $true
  $f = [Diagnostics.Process]::Start($i); Start-Sleep -Milliseconds 1500
  [G]::Line(960, 900, 2, 2); [void][G]::Run([int](($secs - 1.2) * 1000), $at, $acts); if (!$f.WaitForExit(9000)) { $f.Kill(); "BAD $name" } else { "filmed $name $((Get-Item "$Out\$name.mkv").Length)" }
}
try {
  [G]::Cmd('dock'); Start-Sleep -Milliseconds 700; $ic = @((State).dock.icons); [G]::Cmd('dock'); Start-Sleep -Milliseconds 900
  $m = $ic | % { , @([int](($_[0] + $_[2]) / 2), [int](($_[1] + $_[3]) / 2)) }
  "$($m[4][0]) $($m[4][1])" | Out-File "$Out\at.txt" -Encoding ascii
  if ($Sweep) {
    $x = (Get-Content $Sweep -Raw | ConvertFrom-Json) | % { [int]($m[2][0] + $_ * ($m[3][0] - $m[2][0])) }
    1..$Takes | % { [W]::Move($x[0], 1079); Start-Sleep -Milliseconds 700; [W]::Move($x[0], 1040); Start-Sleep -Milliseconds 500; Film "sweep$_" 4 @(, 300) @(, "flip;l:1040,$($x -join ',')") }
    return }
  1..$Takes | % { $k = $_
    # comes at the edge, the pointer crosses the icons, leaves, it goes
    Film "come$k" 5 @(300, 1100, 2200) @("flip;p:$($m[2][0]),700,$($m[2][0]),1079,180", "flip;p:$($m[2][0]),1040,$($m[4][0]),1040,700", "flip;p:$($m[4][0]),1040,$($m[4][0] + 60),700,160"); Start-Sleep -Milliseconds 700
    # a click on an app whose window belongs to another program
    [W]::Move($m[4][0], 1079); Start-Sleep -Milliseconds 700; [W]::Move($m[4][0], $m[4][1]); Start-Sleep -Milliseconds 500
    Film "click$k" 9.5 @(, 300) @(, "flip;c:$($m[4][0] + 5),$($m[4][1])"); 
    # the app closes while the pointer still rests on the Dock, then the pointer leaves
    Start-Process cmd '/c ping -n 4 127.0.0.1 >nul & taskkill /im lkapp.exe' -WindowStyle Hidden
    Film "shut$k" 7 @(300, 4200) @("flip;m:$($m[4][0] + 5),$($m[4][1])", "p:$($m[4][0] + 5),$($m[4][1]),$($m[4][0] + 60),700,160"); Get-Process lkapp -ErrorAction SilentlyContinue | Stop-Process -Force; [W]::Move(960, 500); Start-Sleep -Milliseconds 1200 }
} catch { "$_" } finally { Get-Process lkapp -ErrorAction SilentlyContinue | Stop-Process -Force; [G]::Drop([G]::Mark); [G]::Drop($back); Finish }
