# Pictures in the Dock that Windows cannot give at once: a program whose file only appears after 4 s, and a
# Java window, whose file says "Java" while the window has a picture of its own. About 25 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force "$Out\late" | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Drawing
$late = "$Out\late\late.exe"; Remove-Item $late -ErrorAction SilentlyContinue
# red all over, with a yellow middle: nothing else looks like it
@'
import java.awt.*; import java.awt.image.BufferedImage; import javax.swing.*;
public class J { public static void main(String[] a) { BufferedImage i = new BufferedImage(64, 64, BufferedImage.TYPE_INT_ARGB); Graphics g = i.getGraphics(); g.setColor(Color.RED); g.fillRect(0, 0, 64, 64); g.setColor(Color.YELLOW); g.fillRect(20, 20, 24, 24);
 JFrame f = new JFrame("LKTEST-J"); f.setIconImage(i); f.setBounds(300, 300, 400, 300); f.setAutoRequestFocus(false); f.setVisible(true); } }
'@ | Out-File "$Out\J.java" -Encoding ascii
Begin (@{ onboarded = $true; language = 'en'; color_mode = 'dark'; hide_taskbar = $true; touchpad_enabled = $false; auto_takeover_windows_gestures = $false; reveal_mode = 'always_show'; icon_style = 'solid'; magnification = $false; pinned = @(@{ name = 'Late'; command = $late }) } | ConvertTo-Json -Compress -Depth 4)
function Shot($n) { [W]::Move(960, 500); $r = (State).dock.rest; [W]::Screen($r[0], $r[1], $r[2] - $r[0], $r[3] - $r[1], "$Out\$n.png"); $b = [Drawing.Bitmap]::FromFile("$Out\$n.png"); $red = 0; $blue = 0
  for ($x = 0; $x -lt $b.Width; $x += 2) { for ($y = 0; $y -lt $b.Height; $y += 2) { $c = $b.GetPixel($x, $y); if ($c.R -gt 235 -and $c.G -lt 25 -and $c.B -lt 25) { $red++ }; if ($c.B -gt 220 -and $c.R -lt 90 -and $c.G -gt 100 -and $c.G -lt 190) { $blue++ } } }; $b.Dispose(); @{ red = $red; blue = $blue } }
try {
  $j = Start-Process java -ArgumentList "`"$Out\J.java`"" -WindowStyle Hidden -PassThru
  Start-Sleep -Milliseconds 3500; $a = Shot 'before'; Copy-Item $Exe $late
  Check 'the Java window shows its own picture' (Until { (Shot 'java').red -gt 40 } 9000) "$((Shot 'java').red) red points"
  Check 'a picture that comes late is found' (Until { (Shot 'late').blue -gt $a.blue + 40 } 14000) "$($a.blue) -> $((Shot 'late').blue) blue points"
} catch { "$_" } finally { Get-CimInstance Win32_Process -Filter "Name='java.exe' or Name='javaw.exe'" | ? CommandLine -match 'J\.java' | % { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }; Finish }
