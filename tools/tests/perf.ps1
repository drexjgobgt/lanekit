# Release-build numbers: start time, idle CPU and memory, animation frame times. About 45 s.
param([string]$Exe, [string]$Out)
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Begin '{"onboarded":true,"hide_taskbar":false,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always"}'
function Fx($name) { Start-Sleep -Milliseconds 700; $f = @((State).fx_ms); $d = @(); for ($i = 1; $i -lt $f.Count; $i++) { $d += $f[$i] - $f[$i - 1] }; $d = @($d | sort); if ($d.Count) { "$name : $($f.Count) frames, $([int]$f[-1]) ms, median $([math]::Round($d[$d.Count/2],1)), worst $([math]::Round($d[-1],1)) ms" } else { "$name : no frames" } }
try {
  1..3 | % { Cmd 'goto 2'; Fx "slide $_"; Cmd 'goto 1'; Fx "slide back $_" }
  1..3 | % { Focus $C; Cmd 'minimize'; Fx "genie $_"; Focus $C; Fx "genie back $_" }
  Start-Sleep 5; $lk.Refresh(); $c0 = $lk.TotalProcessorTime.TotalMilliseconds; $t = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep 15; $lk.Refresh()
  "idle: {0:N2} % of one core over {1:N0} s, working set {2:N0} MB, private {3:N0} MB, threads {4}" -f (($lk.TotalProcessorTime.TotalMilliseconds - $c0) / $t.ElapsedMilliseconds * 100), $t.Elapsed.TotalSeconds, ($lk.WorkingSet64 / 1MB), ($lk.PrivateMemorySize64 / 1MB), $lk.Threads.Count
} finally { Finish }
