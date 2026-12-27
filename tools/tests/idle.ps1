# Idle CPU of LaneKit by thread, from CPU cycles (finer than the 15.6 ms clock). About 45 s.
# -Set runs extra `--cmd "set ..."` lines first, to compare one setting at a time.
param([string]$Exe, [string]$Out, [string[]]$Set = @(), [int]$Secs = 30)
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Cy {
 [DllImport("kernel32")] public static extern IntPtr OpenThread(int a,bool i,int t);
 [DllImport("kernel32")] public static extern bool QueryThreadCycleTime(IntPtr h,out ulong c);
 [DllImport("kernel32")] public static extern bool QueryProcessCycleTime(IntPtr h,out ulong c);
 [DllImport("kernel32",CharSet=CharSet.Unicode)] public static extern int GetThreadDescription(IntPtr h,out IntPtr s);
 public static ulong T(int id){var h=OpenThread(0x0800,false,id);ulong c=0;QueryThreadCycleTime(h,out c);CloseHandle(h);return c;}
 public static string N(int id){var h=OpenThread(0x0800,false,id);IntPtr s=IntPtr.Zero;GetThreadDescription(h,out s);CloseHandle(h);return s==IntPtr.Zero?"":Marshal.PtrToStringUni(s);}
 [DllImport("ntdll")] static extern int NtQueryInformationThread(IntPtr h,int c,out IntPtr v,int n,IntPtr r);
 public static long At(int id){var h=OpenThread(0x0040,false,id);IntPtr v;NtQueryInformationThread(h,9,out v,IntPtr.Size,IntPtr.Zero);CloseHandle(h);return v.ToInt64();}
 public static ulong P(IntPtr h){ulong c=0;QueryProcessCycleTime(h,out c);return c;}
 public struct LI{public uint n,t;} [DllImport("user32")] public static extern bool GetLastInputInfo(ref LI l); [DllImport("kernel32")] public static extern uint GetTickCount();
 public static uint Quiet(){var l=new LI();l.n=8;GetLastInputInfo(ref l);return GetTickCount()-l.t;}
 [DllImport("kernel32")] public static extern bool CloseHandle(IntPtr h);
}
'@
Begin '{"onboarded":true,"hide_taskbar":false,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always"}'
try {
  $Set | ? { $_ } | % { Cmd "set $_" }
  Start-Sleep 8; $lk.Refresh()
  $hz = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz' * 1e6
  # one-second slices; a slice with keyboard or mouse input within the last 4 s is counted apart
  $sum = @{}; $q = 0.0; $busy = 0.0; $nq = 0; $nb = 0; $each = @()
  for ($i = 0; $i -lt $Secs; $i++) {
    $lk.Refresh(); $a = @{}; $lk.Threads | % { $a[$_.Id] = [Cy]::T($_.Id) }; $p0 = [Cy]::P($lk.Handle); $t = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Milliseconds 1000
    $pct = ([Cy]::P($lk.Handle) - $p0) / $hz / $t.Elapsed.TotalSeconds * 100
    if ([Cy]::Quiet() -lt 4000) { $busy += $pct; $nb++; continue }
    $q += $pct; $nq++; $each += $pct
    foreach ($id in @($a.Keys)) { $sum[$id] = [double]$sum[$id] + ([Cy]::T($id) - $a[$id]) / $hz / $t.Elapsed.TotalSeconds * 100 }
  }
  $lk.Refresh(); $each = @($each | sort)
  if ($nq -lt 10) { "NOT VALID: only $nq quiet seconds, the PC was in use" }
  if ($nq) { "idle [$($Set -join '; ')]: {0:N3} % of one core over {1} quiet s, median {2:N3}, worst second {3:N2}; WS {4:N0} MB, private {5:N0} MB" -f ($q / $nq), $nq, $each[[int]($nq / 2)], $each[-1], ($lk.WorkingSet64 / 1MB), ($lk.PrivateMemorySize64 / 1MB)
    $sum.GetEnumerator() | sort Value -Descending | select -First 6 | % { $n = [Cy]::N($_.Key); "   {0,6:N3} {1}" -f ($_.Value / $nq), $(if ($n) { $n } else { $at = [Cy]::At($_.Key); $mod = $lk.Modules | ? { $at -ge [int64]$_.BaseAddress -and $at -lt [int64]$_.BaseAddress + $_.ModuleMemorySize } | select -First 1; "thread of $($mod.ModuleName)" }) } }
  if ($nb) { "in use: {0:N3} % over {1} s" -f ($busy / $nb), $nb }
} finally { Finish }
