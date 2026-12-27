param([string]$Exe,[string]$Out)
. "$PSScriptRoot\..\win.ps1"; $env:LANEKIT_HOME=$Out; $env:LANEKIT_TEST_TITLE='LKTEST'
1..5 | % { $t=[Diagnostics.Stopwatch]::StartNew(); $p=Start-Process $Exe -PassThru; while(!([W]::List($p.Id) -match 'True.*LaneKit Dock') -and $t.ElapsedMilliseconds -lt 8000){Start-Sleep -Milliseconds 5}; "Dock window after $($t.ElapsedMilliseconds) ms"; Start-Sleep -Milliseconds 600; & $Exe --cmd quit | Out-Null; [void]$p.WaitForExit(4000) }
