// What a process holds and spends, asked from Windows: memory by kind, handles, CPU and wake-ups per thread, graphics memory.
using System;using System.Collections.Generic;using System.Linq;using System.Runtime.InteropServices;using System.Text;
public class Tb{
 [DllImport("kernel32")]static extern IntPtr OpenProcess(uint a,bool i,int p);[DllImport("kernel32")]static extern bool CloseHandle(IntPtr h);
 [DllImport("kernel32")]static extern IntPtr VirtualQueryEx(IntPtr h,IntPtr a,out MBI m,IntPtr n);[DllImport("user32")]static extern int GetGuiResources(IntPtr h,int f);
 [DllImport("kernel32")]static extern bool GetProcessHandleCount(IntPtr h,out int n);[DllImport("psapi")]static extern bool GetProcessMemoryInfo(IntPtr h,out PMC m,int n);
 [DllImport("kernel32")]static extern bool ReadProcessMemory(IntPtr h,IntPtr a,byte[] b,IntPtr n,out IntPtr r);
 [DllImport("ntdll")]static extern int NtQuerySystemInformation(int c,IntPtr b,int n,out int r);
 [DllImport("kernel32")]static extern IntPtr OpenThread(int a,bool i,int t);[DllImport("kernel32")]static extern bool QueryThreadCycleTime(IntPtr h,out ulong c);[DllImport("kernel32")]static extern bool QueryProcessCycleTime(IntPtr h,out ulong c);
 [DllImport("kernel32",CharSet=CharSet.Unicode)]static extern int GetThreadDescription(IntPtr h,out IntPtr s);[DllImport("ntdll")]static extern int NtQueryInformationThread(IntPtr h,int k,out IntPtr v,int n,IntPtr r);
 [StructLayout(LayoutKind.Sequential)]public struct MBI{public IntPtr b,ab;public uint ap;public uint x;public IntPtr size;public uint state,prot,type;public uint y;}
 [StructLayout(LayoutKind.Sequential)]public struct PMC{public int cb,faults;public IntPtr peakws,ws,a,b,c,d,pagefile,peakpf,priv;}
 public class S{public double Private,Ws,Peak;public int Handles,Gdi,User,Threads;}
 public static S Now(int pid){var h=OpenProcess(0x1410,false,pid);var m=new PMC();m.cb=Marshal.SizeOf(typeof(PMC));GetProcessMemoryInfo(h,out m,m.cb);int n;GetProcessHandleCount(h,out n);
  var s=new S{Private=(long)m.priv/1048576.0,Ws=(long)m.ws/1048576.0,Peak=(long)m.peakpf/1048576.0,Handles=n,Gdi=GetGuiResources(h,0),User=GetGuiResources(h,1)};CloseHandle(h);return s;}
 // committed private memory, one line per allocation, largest first
 public static List<string> Map(int pid,int least){var h=OpenProcess(0x1410,false,pid);var d=new Dictionary<long,long[]>();long a=0;MBI m;while(VirtualQueryEx(h,(IntPtr)a,out m,(IntPtr)Marshal.SizeOf(typeof(MBI)))!=IntPtr.Zero){long z=(long)m.size;if(m.state==0x1000&&(m.type==0x20000||m.type==0x1000000&&(m.prot&0xCC)!=0&&(m.prot&0x08)==0)){long k=(long)m.ab;if(!d.ContainsKey(k))d[k]=new long[]{0,m.type,m.prot,0};d[k][0]+=z;if((m.prot&0x100)!=0)d[k][3]=1;}a=(long)m.b+z;if(a<=0||a>0x7FFFFFFF0000)break;}
  var o=new List<string>();long img=d.Values.Where(v=>v[1]==0x1000000).Sum(v=>v[0]),st=d.Values.Where(v=>v[3]==1).Sum(v=>v[0]),all=d.Values.Sum(v=>v[0]);o.Add(string.Format("private {0:N1} MB: written parts of programs {1:N1}, stacks {2:N1}, the rest {3:N1} in {4} blocks",all/1048576.0,img/1048576.0,st/1048576.0,(all-img-st)/1048576.0,d.Count));
  foreach(var e in d.Where(e=>e.Value[1]!=0x1000000&&e.Value[3]==0&&e.Value[0]>=least).OrderByDescending(e=>e.Value[0]))o.Add(string.Format("{0:x12} {1,8:N0} KB prot {2:x}",e.Key,e.Value[0]/1024,e.Value[2]));CloseHandle(h);return o;}
 public class T{public int id;public ulong cyc;public uint sw;public string name;}
 public static Dictionary<int,T> Threads(int pid){int n=1<<20,r;IntPtr b;while(true){b=Marshal.AllocHGlobal(n);if(NtQuerySystemInformation(5,b,n,out r)==0)break;Marshal.FreeHGlobal(b);n*=2;}
  var o=new Dictionary<int,T>();long p=(long)b;while(true){int next=Marshal.ReadInt32((IntPtr)p),c=Marshal.ReadInt32((IntPtr)(p+4));if((long)Marshal.ReadIntPtr((IntPtr)(p+80))==pid){for(int i=0;i<c;i++){long t=p+256+i*80;int id=(int)(long)Marshal.ReadIntPtr((IntPtr)(t+48));var h=OpenThread(0x0840,false,id);ulong cy=0;QueryThreadCycleTime(h,out cy);IntPtr s=IntPtr.Zero,v;GetThreadDescription(h,out s);NtQueryInformationThread(h,9,out v,8,IntPtr.Zero);var nm=s==IntPtr.Zero?"":Marshal.PtrToStringUni(s);CloseHandle(h);o[id]=new T{id=id,cyc=cy,sw=(uint)Marshal.ReadInt32((IntPtr)(t+64)),name=nm==""?((long)v).ToString():nm};}}if(next==0)break;p+=next;}Marshal.FreeHGlobal(b);return o;}
 public static ulong Cyc(int pid){var h=OpenProcess(0x1000,false,pid);ulong c;QueryProcessCycleTime(h,out c);CloseHandle(h);return c;}
}
