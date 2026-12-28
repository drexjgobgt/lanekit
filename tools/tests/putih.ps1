# Does a panel flash white the first time it opens after a start? Films -N starts; look for a sudden white area.
param([string]$Exe, [string]$Out, [int]$N = 10, [string]$What = "search")
Remove-Item "$Out\*.mkv" -ErrorAction SilentlyContinue; New-Item -ItemType Directory -Force "$Out\LaneKit" | Out-Null; $env:LANEKIT_HOME = $Out; $o = $Out; $e = $Exe
'{"onboarded":true,"language":"en","animations":"on","touchpad_enabled":false,"auto_takeover_windows_gestures":false,"hide_taskbar":false}'|Out-File "$o\LaneKit\config.json" -Encoding ascii
1..$N|%{ $p=Start-Process $e -PassThru; Start-Sleep -Milliseconds 3000
$i=New-Object Diagnostics.ProcessStartInfo 'ffmpeg',"-v error -y -f lavfi -i ddagrab=framerate=60:draw_mouse=0,hwdownload,format=bgra -t 2.4 -vf scale=960:540:flags=neighbor -c:v libx264 -preset ultrafast -qp 20 `"$o\$_.mkv`""; $i.UseShellExecute=$false;$i.CreateNoWindow=$true;$f=[Diagnostics.Process]::Start($i)
Start-Sleep -Milliseconds 1300; & $e --cmd $What|Out-Null; [void]$f.WaitForExit(6000); & $e --cmd escape|Out-Null; & $e --cmd quit|Out-Null; if(!$p.WaitForExit(4000)){$p.Kill()} }
