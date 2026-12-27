# Uninstalling from the app list, with a made-up app that this test installs itself.
# Nothing else on the PC is removed. Real keys, one click. About 30 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
$own = "$Out\app_$(Get-Random)"; New-Item -ItemType Directory $own | Out-Null; $note = "$own\removed.txt"
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AaLkGone'; $lnk = [Environment]::GetFolderPath('Programs') + '\Aa LK Gone.lnk'
$code = 'using System;using System.IO;using Microsoft.Win32;class P{static void Main(string[] a){if(a.Length==0)return;File.WriteAllText(a[1],a[0]);Registry.CurrentUser.DeleteSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\AaLkGone");File.Delete(a[2]);}}'
Add-Type -OutputAssembly "$own\AaLkGone.exe" -OutputType WindowsApplication -TypeDefinition $code
New-Item $key -Force | Out-Null; Set-ItemProperty $key DisplayName 'Aa LK Gone 1.2.3'; Set-ItemProperty $key InstallLocation $own
Set-ItemProperty $key UninstallString "`"$own\AaLkGone.exe`" remove `"$note`" `"$lnk`""
$l = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk); $l.TargetPath = "$own\AaLkGone.exe"; $l.Save(); Start-Sleep 2
function Mine { [bool]([W]::List($lk.Id) | ? { $_.StartsWith("$(Fg)|") }) }
function Find($t) { Focus $A; Cmd 'app_grid'; [void](Until { (State).placed }); Start-Sleep -Milliseconds 500; if (-not (Mine)) { throw 'the app list has no keyboard' }; [Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds 500 }
function Asks($p) { Until { "$((State).ask)" -like $p } 2500 }
try {
  Begin '{"onboarded":true,"language":"en","touchpad_enabled":false,"auto_takeover_windows_gestures":false,"animations":"on","notifications":false}'
  [void](Until { (State).apps -gt 9 } 8000)
  Find 'aa lk gone'; $n = (State).apps; Raw 0x2E; $o = Asks 'Aa LK Gone Aa LK Gone 1.2.3'
  Check 'Delete asks first and names the program' ($o -and -not (Test-Path $note)) "$((State).ask)"
  Raw 0x1B; Start-Sleep -Milliseconds 300; $s = State
  Check 'Esc cancels, the list stays, nothing is removed' (!$s.ask -and $s.overlay -eq 'Apps' -and $s.query -eq 'aa lk gone' -and -not (Test-Path $note))
  # the bin on the tile: first tile of the results, 125 % scale
  [W]::Move(365, 330); Start-Sleep -Milliseconds 200; [W]::Move(421, 266); Start-Sleep -Milliseconds 300
  if (Mine) { [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 50; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
  Check 'the bin on a tile asks too' (Asks 'Aa LK Gone Aa LK Gone 1.2.3') "$((State).ask)"
  Start-Sleep -Milliseconds 500; Raw 0x0D; $gone = Until { Test-Path $note } 5000
  Check 'Enter starts its own uninstaller' $gone "$(if ($gone) { Get-Content $note })"
  Check 'the list closes' (Until { !(State).overlay } 1500)
  Check 'the app leaves the list by itself' (Until { (State).apps -eq $n - 1 } 16000) "$n -> $((State).apps)"
  Find 'character map'; Raw 0x2E; $o = Asks 'Character Map*Fixed*'; Start-Sleep -Milliseconds 500; Raw 0x0D; Start-Sleep -Milliseconds 300; $s = State
  Check 'a part of Windows cannot be uninstalled' ($o -and $s.overlay -eq 'Apps') "$($s.ask)"
  Raw 0x1B; Raw 0x1B; Raw 0x1B
} catch { "STOP $_" } finally {
  Finish; Remove-Item $key -Recurse -ErrorAction SilentlyContinue; Remove-Item $lnk -ErrorAction SilentlyContinue
}
