# Force-kills LaneKit while it hides the taskbar and holds the touchpad swipes, then checks that Windows is back as it was.
param([string]$Exe, [string]$Out)
Add-Type @'
using System;using System.Runtime.InteropServices;
public class T{[DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);[DllImport("user32")]public static extern bool IsWindowVisible(IntPtr h);[DllImport("user32")]public static extern bool ShowWindow(IntPtr h,int n);
[StructLayout(LayoutKind.Sequential)]public struct A{public int cb;public IntPtr h;public uint m,e;public int l,t,r,b;public IntPtr p;}
[DllImport("shell32")]public static extern IntPtr SHAppBarMessage(uint m,ref A a);public static long State(){var a=new A();a.cb=Marshal.SizeOf(a);return (long)SHAppBarMessage(4,ref a);}}
'@
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad'
function Snap { $p = Get-ItemProperty $key; $g = ($p.PSObject.Properties | ? Name -match 'Finger' | sort Name | % { "$($_.Name)=$($_.Value)" }) -join ';'; [pscustomobject]@{ bar = [T]::IsWindowVisible([T]::FindWindow('Shell_TrayWnd', $null)); auto = [T]::State(); touch = $g } }
New-Item -ItemType Directory -Force "$Out\LaneKit" | Out-Null; Remove-Item "$Out\LaneKit\*" -Recurse -Force -ErrorAction SilentlyContinue
$env:LANEKIT_HOME = $Out; $env:LANEKIT_TEST_TITLE = 'LKTEST'
'{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":true,"auto_takeover_windows_gestures":true}' | Out-File "$Out\LaneKit\config.json" -Encoding ascii
# start from known values, put the real ones back at the end
$names = 'ThreeFingerSlideEnabled', 'FourFingerSlideEnabled'; $real = @{}
foreach ($n in $names) { $real[$n] = (Get-ItemProperty $key).$n; Set-ItemProperty $key $n 1 -Type DWord }
try {
$before = Snap; if (-not $before.bar) { throw 'the taskbar is already hidden, this test would prove nothing' }
foreach ($how in 'kill', 'quit') {
  $lk = Start-Process $Exe -PassThru; Start-Sleep -Milliseconds 3000; $during = Snap
  if ($how -eq 'kill') { Stop-Process -Id $lk.Id -Force } else { & $Exe --cmd quit; [void]$lk.WaitForExit(4000) }
  $w = [Diagnostics.Stopwatch]::StartNew(); do { Start-Sleep -Milliseconds 40; $after = Snap; $same = ($after | ConvertTo-Json) -eq ($before | ConvertTo-Json) } until ($same -or $w.ElapsedMilliseconds -gt 5000)
  "$(if ($same -and -not $during.bar -and $during.touch -ne $before.touch) {'PASS'} else {'FAIL'}) ${how}: taskbar and swipes restored in $($w.ElapsedMilliseconds) ms"
  "  before $($before | ConvertTo-Json -Compress)"; "  during $($during | ConvertTo-Json -Compress)"; "  after  $($after | ConvertTo-Json -Compress)"
}
# leave at many different moments: hiding and showing the taskbar must never overlap
$bad = 0; $hid = 0
foreach ($i in 0..11) {
  $lk = Start-Process $Exe -PassThru; Start-Sleep -Milliseconds (1100 + 37 * $i); if (-not [T]::IsWindowVisible([T]::FindWindow('Shell_TrayWnd', $null))) { $hid++ }
  & $Exe --cmd quit; [void]$lk.WaitForExit(4000); Start-Sleep -Milliseconds 500
  if (-not (Snap).bar) { $bad++; [void][T]::ShowWindow([T]::FindWindow('Shell_TrayWnd', $null), 5) }
}
"$(if ($bad -eq 0 -and $hid -ge 10) {'PASS'} else {'FAIL'}) 12 quits: taskbar was hidden $hid times and stayed away after $bad"
} finally { [void][T]::ShowWindow([T]::FindWindow('Shell_TrayWnd', $null), 5); foreach ($n in $names) { if ($null -eq $real[$n]) { Remove-ItemProperty $key $n -ErrorAction SilentlyContinue } else { Set-ItemProperty $key $n $real[$n] -Type DWord } } }
