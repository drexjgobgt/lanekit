# Lyrics from end to end: Chrome plays silence under the name of a real song, LaneKit asks lrclib.net and
# shows the lines in the Control Center. Look at the two pictures: the line must have moved on. About 35 s. Needs the internet and ffmpeg.
param([string]$Exe, [string]$Out, [string]$Title = 'Never Gonna Give You Up', [string]$Artist = 'Rick Astley', [int]$Len = 213)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
$dir = Join-Path $env:TEMP ('lk-song-' + [guid]::NewGuid().ToString('N')); [void](New-Item -ItemType Directory $dir)
& ffmpeg -loglevel error -f lavfi -i anullsrc=r=8000:cl=mono -t $Len "$dir\s.wav"
"<!doctype html><title>LKTESTSONG</title><audio id=a src=s.wav autoplay></audio><script>navigator.mediaSession.metadata=new MediaMetadata({title:'$Title',artist:'$Artist'});a.onplaying=()=>{if(a.currentTime<40)a.currentTime=45;document.title='LKTESTSONG on'}</script>" | Set-Content "$dir\p.html" -Encoding utf8
$web = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"edge_hover","notch_visibility":"always_show","notifications":false,"show_music":true,"lyrics":true,"language":"en","color_mode":"dark"}'
try {
  Start-Process $web -ArgumentList "--user-data-dir=`"$dir\u`"", '--no-first-run', '--no-default-browser-check', '--autoplay-policy=no-user-gesture-required', '--window-size=500,300', '--window-position=0,600', "--app=file:///$($dir -replace '\\','/')/p.html"
  Check 'the song plays' (Until { @(Get-Process chrome -ErrorAction SilentlyContinue | ? { $_.MainWindowTitle -eq 'LKTESTSONG on' }).Count } 12000)
  Start-Sleep 3; Cmd 'control_center'; Start-Sleep 4; [W]::Screen(200, 0, 1520, 920, "$Out\lirik1.png"); Start-Sleep 5; [W]::Screen(200, 0, 1520, 920, "$Out\lirik2.png"); Cmd 'control_center'
} catch { "$_"; Check 'ran to the end' $false "$_" }
finally {
  Get-Process chrome -ErrorAction SilentlyContinue | ? { $_.MainWindowTitle -like 'LKTESTSONG*' } | % { [void]$_.CloseMainWindow() }
  Finish; Start-Sleep 2; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}
