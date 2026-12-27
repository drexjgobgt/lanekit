# Which module started each busy thread, and which windows LaneKit has before and after a setting. About 25 s.
param([string]$Exe, [string]$Out, [string]$Set = '')
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Th {
 [DllImport("kernel32")] static extern IntPtr OpenThread(int a,bool i,int t); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
 [DllImport("kernel32")] static extern bool QueryThreadCycleTime(IntPtr h,out ulong c);
 [DllImport("ntdll")] static extern int NtQueryInformationThread(IntPtr h,int k,out IntPtr v,int n,IntPtr r);
 public static ulong T(int id){var h=OpenThread(0x0800,false,id);ulong c=0;QueryThreadCycleTime(h,out c);CloseHandle(h);return c;}
 public static long A(int id){var h=OpenThread(0x0040,false,id);IntPtr v;NtQueryInformationThread(h,9,out v,IntPtr.Size,IntPtr.Zero);CloseHandle(h);return (long)v;}
}
'@
Begin '{"onboarded":true,"hide_taskbar":false,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always"}'
try {
  Start-Sleep 3; 'before:'; [W]::List($lk.Id)
  if ($Set) { Cmd "set $Set"; Start-Sleep 4; "after ${Set}:"; [W]::List($lk.Id) }
  $lk.Refresh(); $a = @{}; $lk.Threads | % { $a[$_.Id] = [Th]::T($_.Id) }; Start-Sleep 12; $lk.Refresh()
  $lk.Threads | % { $id = $_.Id; $ad = [Th]::A($id); $m = $lk.Modules | ? { $b = [long]$_.BaseAddress; $ad -ge $b -and $ad -lt $b + $_.ModuleMemorySize } | select -First 1
    [pscustomobject]@{ mc = [math]::Round(([Th]::T($id) - [uint64]$a[$id]) / 1e6, 1); id = $id; from = "$($m.ModuleName)+$('{0:x}' -f ($ad - [long]$m.BaseAddress))"; sw = $_.WaitReason } } | sort mc -Descending | select -First 9 | ft -AutoSize | Out-String
} finally { Finish }
