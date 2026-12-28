# Every panel opens and closes twice: with the pointer at rest on the Dock, and while it runs along the Dock
# (or the Notch) like a fast mouse. Both have to take the same time. With a panel that covers the Dock open,
# the Dock must also keep still under it. -Only takes names split by commas. About 2 min.
param([string]$Exe, [string]$Out, [int]$Each = 3, [string]$Only = '', [int]$Hz = 1000)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition ((Get-Content "$PSScriptRoot\gerak.cs" -Raw) + @'
public class Jig{[DllImport("user32")]static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);static volatile bool on;static Thread t;public static int Sent;
 public static void Start(int x0,int x1,int y,int hz){on=true;Sent=0;t=new Thread(()=>{var b=Screen.PrimaryScreen.Bounds;var w=Stopwatch.StartNew();double next=0;while(on){double s=w.Elapsed.TotalSeconds;if(s<next){Thread.SpinWait(200);continue;}next=s+1.0/hz;double k=Math.Abs((s/0.7)%2-1);int x=(int)(x0+(x1-x0)*k),z=y+(Sent&1);mouse_event(0x8001,(x*65536+32768)/b.Width,(z*65536+32768)/b.Height,0,IntPtr.Zero);Sent++;}});t.IsBackground=true;t.Start();}
 public static void Stop(){on=false;if(t!=null)t.Join();}}
'@)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
$esc = 'escape'
$list = @(
  @('tray', (850,860,340,2), 'tray', $esc), @('wallpick', (0,540,1920,2), 'wall_picker', $esc), @('search', (960,120,2,700), 'search', $esc), @('apps', (0,540,1920,2), 'app_grid', $esc),
  @('mission', (0,560,1920,2), 'mission', 'mission'), @('clipboard', (960,120,2,700), 'clipboard', $esc), @('cheat', (200,540,1520,2), 'cheat_sheet', $esc), @('alttab', (500,475,920,2), '+A4;+09;-09', '-A4'), @('panel', (1000,50,2,500), 'control_center', 'control_center'))
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","notch_visibility":"always_show","show_clock":false,"notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark","animations":"on"}'
$back = [G]::Back(); foreach ($h in $A, $B, $C) { [void][W]::SetForegroundWindow($h) }; Start-Sleep -Milliseconds 900
function Med($v) { $v = @($v | sort); if ($v.Count) { $v[[int][Math]::Floor(($v.Count - 1) / 2)] } else { -1 } }
$rows = @()
try {
  $d = (State).dock.rest; $y = [int](($d[1] + $d[3]) / 2); $l = $d[0] + 30; $r = $d[2] - 30
  foreach ($s in $list) {
    if ($Only -and $s[0] -notin $Only.Split(',')) { continue }
    foreach ($how in 'rest', 'dock', 'notch') {
      if ($how -eq 'notch' -and $s[0] -notin 'tray', 'panel', 'search', 'alttab') { continue }
      $o = @(); $z = @(); $n = 0
      for ($i = 0; $i -lt $Each; $i++) {
        if ([G]::Person()) { throw 'STOP a person is back' }
        [G]::Act("m:$l,$y"); Start-Sleep -Milliseconds 300; [G]::Line($s[1][0], $s[1][1], $s[1][2], $s[1][3])
        if ($how -eq 'dock') { [Jig]::Start($l, $r, $y, $Hz) } elseif ($how -eq 'notch') { [Jig]::Start(860, 1060, 12, $Hz) }
        $w = $null; $p0 = (State).paints; $rec = [G]::Run(1900, @(150, 1050), @($s[2], $s[3])); $p1 = (State).paints
        [Jig]::Stop(); $n = [Jig]::Sent
        $o += , [G]::Part($rec, $rec.marks[0], $rec.marks[1] - 40, [ref]$w); $z += , [G]::Part($rec, $rec.marks[1], 1890, [ref]$w)
        Cmd 'escape'; [void](Until { $q = State; -not $q.placed -and -not $q.notch.panel } 1500); if ((State).notch.panel) { Cmd 'control_center'; Start-Sleep -Milliseconds 400 }
      }
      $o = @($o | ? { $_ }); $z = @($z | ? { $_ }); $f = { param($v, $k) [int](Med ($v | % { $_[$k] })) }
      $row = [pscustomobject]@{ panel = $s[0]; pointer = $how; open = (& $f $o 0); open95 = (& $f $o 1); worst = [int](($o | % { $_[1] } | measure -Max).Maximum); still = (& $f $o 5); close = (& $f $z 0); close95 = (& $f $z 1); closeworst = [int](($z | % { $_[1] } | measure -Max).Maximum); seen = "$($o.Count)/$($z.Count)"; paints = "$($p1[0] - $p0[0]) $($p1[1] - $p0[1]) $($p1[2] - $p0[2])" }
      $rows += $row; "{0,-10} {1,-6} open {2,4} 95% {3,4} worst {4,4} still {5,3} | close {6,4} 95% {7,4} worst {8,4} | seen {9}  paints d n o {10}" -f $row.panel, $how, $row.open, $row.open95, $row.worst, $row.still, $row.close, $row.close95, $row.closeworst, $row.seen, $row.paints
    }
  }
} catch { "$_ $($_.ScriptStackTrace)" } finally { [Jig]::Stop(); foreach ($k in 0xA4, 9) { [G]::K($k, $true) }; [G]::Drop($back); $rows | ConvertTo-Json | Out-File "$Out\sambil.json" -Encoding utf8; Finish }
