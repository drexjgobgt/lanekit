// Drives Alt+Tab and Win+Tab like a person would and watches what the screen does.
//   switch.exe windows <secs>          three windows, each on its own thread
//   switch.exe burn <threads> <secs>   keep the CPU busy
//   switch.exe idle                    seconds since the last input
//   switch.exe probe                   which windows Windows itself shows for both shortcuts
//   switch.exe drive <pid> <out> <what> <seed> <count>
// Only LKTEST windows are ever targets. Real input from the person stops the run.
using System; using System.Collections.Generic; using System.Diagnostics; using System.Drawing; using System.IO; using System.Linq;
using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms;
static class N {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct KI { public ushort vk, scan; public uint flags, time; public IntPtr extra; public int p1, p2; }
  [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public KI ki; }
  [StructLayout(LayoutKind.Sequential)] public struct RID { public ushort page, usage; public uint flags; public IntPtr h; }
  [StructLayout(LayoutKind.Sequential)] public struct RIH { public uint type, size; public IntPtr dev, wp; }
  [StructLayout(LayoutKind.Sequential)] public struct LII { public uint s, t; }
  public delegate bool EP(IntPtr h, IntPtr l);
  [DllImport("user32")] public static extern bool EnumWindows(EP p, IntPtr l);
  [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] public static extern bool ShowWindowAsync(IntPtr h, int c);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr h, int m, IntPtr w, IntPtr l);
  [DllImport("user32")] public static extern uint SendInput(int n, INPUT[] i, int s);
  [DllImport("user32")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] public static extern bool GetCursorPos(out Point p);
  [DllImport("user32")] public static extern uint MapVirtualKey(uint c, uint t);
  [DllImport("user32")] public static extern short GetAsyncKeyState(int v);
  [DllImport("user32")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32")] public static extern bool RegisterRawInputDevices(RID[] r, int n, int s);
  [DllImport("user32")] public static extern int GetRawInputData(IntPtr h, uint c, out RIH d, ref int size, int hs);
  public delegate void WE(IntPtr k, uint e, IntPtr h, int o, int c, uint t, uint m);
  [DllImport("user32")] public static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr m, WE p, uint pid, uint tid, uint f);
  [DllImport("user32")] public static extern bool GetLastInputInfo(ref LII l);
  [DllImport("user32")] public static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32")] public static extern uint GetPixel(IntPtr dc, int x, int y);
  [DllImport("dwmapi")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [DllImport("winmm")] public static extern uint timeBeginPeriod(uint p);
  [DllImport("shell32")] public static extern int SHQueryUserNotificationState(out int s);
  [DllImport("kernel32")] public static extern IntPtr OpenThread(uint a, bool i, uint id);
  [DllImport("kernel32")] public static extern uint SuspendThread(IntPtr h);
  [DllImport("kernel32")] public static extern uint ResumeThread(IntPtr h);
  [DllImport("kernel32")] public static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32", CharSet = CharSet.Unicode)] public static extern int GetThreadDescription(IntPtr h, out IntPtr s);
  public static string Cls(IntPtr h) { var s = new StringBuilder(128); GetClassName(h, s, 128); return s.ToString(); }
  public static string Text(IntPtr h) { var s = new StringBuilder(128); GetWindowText(h, s, 128); return s.ToString(); }
  public static uint Pid(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return p; }
  public static bool Cloaked(IntPtr h) { int v; return DwmGetWindowAttribute(h, 14, out v, 4) == 0 && v != 0; }
  public static double Idle() { var l = new LII { s = 8 }; GetLastInputInfo(ref l); return unchecked((uint)Environment.TickCount - l.t) / 1000.0; }
  public static List<IntPtr> All() { var v = new List<IntPtr>(); EnumWindows((h, l) => { v.Add(h); return true; }, IntPtr.Zero); return v; }
}
class Win : Form {
  protected override void WndProc(ref Message m) {
    if (m.Msg == 0x8001) { Thread.Sleep((int)m.WParam); return; }
    if (m.Msg == 0x8002) { bool on = m.WParam != IntPtr.Zero; FormBorderStyle = on ? FormBorderStyle.None : FormBorderStyle.Sizable; if (on) Bounds = Screen.PrimaryScreen.Bounds; else SetBounds(260, 160, 700, 440); return; }
    base.WndProc(ref m);
  }
}
class Raw : Form { // only learns that a real device moved, never which key
  public static volatile bool Real;
  protected override CreateParams CreateParams { get { var c = base.CreateParams; c.Parent = new IntPtr(-3); return c; } }
  public void Listen() { var r = new[] { new N.RID { page = 1, usage = 6, flags = 0x100, h = Handle }, new N.RID { page = 1, usage = 2, flags = 0x100, h = Handle } }; N.RegisterRawInputDevices(r, 2, Marshal.SizeOf(typeof(N.RID))); }
  protected override void WndProc(ref Message m) {
    if (m.Msg == 0xFF) { N.RIH h; int s = Marshal.SizeOf(typeof(N.RIH)); if (N.GetRawInputData(m.LParam, 0x10000005, out h, ref s, s) > 0 && h.dev != IntPtr.Zero) Real = true; }
    base.WndProc(ref m);
  }
}
class Stop : Exception { public Stop(string s) : base(s) { } }
static class P {
  const byte ALT = 0xA4, WIN = 0x5B, TAB = 9, SHIFT = 0xA0, CTRL = 0xA2, ESC = 0x1B, LEFT = 0x25, RIGHT = 0x27;
  static readonly IntPtr MAGIC = new IntPtr(0x4C4B1701); // LaneKit ignores keys marked like this
  static Stopwatch T = Stopwatch.StartNew();
  static double Now { get { return T.Elapsed.TotalMilliseconds; } }
  static uint pid; static IntPtr overlay; static IntPtr[] W; static string dir; static Random rnd;
  static HashSet<IntPtr> before = new HashSet<IntPtr>();
  // ---- what the watcher saw
  class Span { public double a, b = -1; }
  static List<Span> spans = new List<Span>(); static List<string> native = new List<string>(); static volatile bool shown, stop; static double maxGap;
  static bool IsNative(string c) { return c == "XamlExplorerHostIslandWindow" || c == "MultitaskingViewFrame" || c == "TaskSwitcherWnd" || c == "ForegroundStaging" || c == "TaskSwitcherOverlayWnd"; }
  static bool Up(IntPtr h) { N.R r; return N.IsWindowVisible(h) && N.GetWindowRect(h, out r) && r.r - r.l > 60 && r.b - r.t > 60 && r.l > -20000 && !N.Cloaked(h); }
  static void Watch() {
    double last = Now, scan = 0; bool nat = false; var cand = new List<IntPtr>();
    while (!stop) {
      double t = Now; maxGap = Math.Max(maxGap, t - last); last = t;
      N.R r; bool on = N.GetWindowRect(overlay, out r) && r.l > -20000;
      if (on != shown) { lock (spans) { if (on) spans.Add(new Span { a = t }); else if (spans.Count > 0) spans[spans.Count - 1].b = t; } shown = on; }
      if (t - scan > 8) {
        scan = t; cand.Clear();
        foreach (var h in N.All()) { var c = N.Cls(h); if (c != "ForegroundStaging" && IsNative(c) && !before.Contains(h) && Up(h)) cand.Add(h); }
        var f = N.GetForegroundWindow(); var fc = N.Cls(f);
        bool n = cand.Count > 0 || (fc != "ForegroundStaging" && IsNative(fc));
        if (n && !nat) lock (native) native.Add(Math.Round(t) + " " + (cand.Count > 0 ? N.Cls(cand[0]) : fc));
        nat = n;
      }
      Thread.Sleep(1);
    }
  }
  // a quick native switch comes to the front for a moment only: Windows reports that one itself
  static N.WE front = (k, e, h, o, c, t, m) => { var n = N.Cls(h); if (n != "ForegroundStaging" && IsNative(n)) lock (native) native.Add(Math.Round(Now) + " front " + n); };
  // ---- keys
  static void Key(byte vk, bool up, bool hidden) {
    if (Raw.Real && !up) throw new Stop("real input: the person is back");
    var i = new N.INPUT[1]; i[0].type = 1; i[0].ki.vk = vk; i[0].ki.scan = (ushort)N.MapVirtualKey(vk, 0);
    i[0].ki.flags = (up ? 2u : 0u) | ((vk >= 0x21 && vk <= 0x2E) || vk == WIN ? 1u : 0u); if (hidden) i[0].ki.extra = MAGIC;
    N.SendInput(1, i, Marshal.SizeOf(typeof(N.INPUT)));
  }
  static void D(byte v) { Key(v, false, false); } static void U(byte v) { Key(v, true, false); }
  static void Tap(byte v, int hold) { D(v); Nap(hold); U(v); }
  static void Nap(int ms) { if (ms > 0) Thread.Sleep(ms); }
  static void AllUp() { foreach (var v in new[] { TAB, ESC, LEFT, RIGHT, SHIFT, CTRL, ALT, WIN }) if ((N.GetAsyncKeyState(v) & 0x8000) != 0) { Key(v, true, false); Key(v, true, true); } }
  static bool Until(Func<bool> f, int ms) { double t = Now; while (Now - t < ms) { if (f()) return true; Thread.Sleep(2); } return f(); }
  // ---- windows
  static List<IntPtr> Order() { var o = N.All().Where(h => W.Contains(h) && N.IsWindowVisible(h)).ToList(); return o.Where(h => !N.IsIconic(h)).Concat(o.Where(h => N.IsIconic(h))).ToList(); }
  static bool Focus(IntPtr h) {
    for (int i = 0; i < 4; i++) { if (N.IsIconic(h)) N.ShowWindowAsync(h, 9); Key(0xE8, false, true); Key(0xE8, true, true); N.SetForegroundWindow(h); if (Until(() => N.GetForegroundWindow() == h, 300)) return true; }
    return false;
  }
  static string Name(IntPtr h) { int i = Array.IndexOf(W, h); return i >= 0 ? "ABC".Substring(i, 1) : h == overlay ? "overlay" : h == IntPtr.Zero ? "none" : "other"; }
  static List<IntPtr> model;
  static IntPtr Commit(int steps) { int n = model.Count; var w = model[((steps % n) + n) % n]; model.Remove(w); model.Insert(0, w); return w; }
  // ---- results
  class Tally { public int n, native, stuck, wrong, flicker, noresult; public List<double> lat = new List<double>(), settle = new List<double>(); public List<string> bad = new List<string>(); }
  static SortedDictionary<string, Tally> res = new SortedDictionary<string, Tally>(StringComparer.Ordinal);
  static Tally Get(string s) { if (!res.ContainsKey(s)) res[s] = new Tally(); return res[s]; }
  static void Reset() {
    AllUp(); if (N.GetForegroundWindow() == overlay && shown) { Tap(ESC, 15); Until(() => !shown, 600); }
    if (shown) { D(ALT); D(TAB); U(TAB); Nap(60); D(ESC); U(ESC); U(ALT); Until(() => !shown, 800); }
    var fc = N.Cls(N.GetForegroundWindow()); if (IsNative(fc)) { Key(ESC, false, true); Key(ESC, true, true); Nap(250); }
    if (!W.Contains(N.GetForegroundWindow())) Focus(W[0]);
    Nap(180); model = Order();
  }
  static void Ready() { // the starting point must be sound, or the result would mean nothing
    if (shown || model == null || N.GetForegroundWindow() != model[0]) Reset();
    if (!W.Contains(N.GetForegroundWindow())) throw new Stop("no test window in front, got " + N.Cls(N.GetForegroundWindow()));
    lock (spans) spans.Clear(); lock (native) native.Clear();
  }
  // want: the window that must be in front afterwards. seen: the panel must have been on screen.
  static void Judge(string name, string how, double t0, double tabAt, IntPtr want, bool? seen, double released) {
    var t = Get(name); t.n++; var why = new List<string>();
    bool ok = Until(() => N.GetForegroundWindow() == want && !shown, 1500); if (ok) t.settle.Add(Now - released);
    Nap(30);
    lock (native) if (native.Count > 0) { t.native++; why.Add("native:" + native[0]); }
    if (shown) { t.stuck++; why.Add("panel still there"); }
    if (N.GetForegroundWindow() != want) { t.wrong++; why.Add("front " + Name(N.GetForegroundWindow()) + " want " + Name(want)); }
    lock (spans) {
      if (seen == true && spans.Count == 0) { t.noresult++; why.Add("nothing shown"); }
      if (spans.Any(s => s.b > 0 && s.b - s.a < 80)) { t.flicker++; why.Add("flash " + Math.Round(spans.Where(s => s.b > 0).Min(s => s.b - s.a)) + " ms"); }
      else if (seen != null && spans.Count > 1) { t.flicker++; why.Add("panel came " + spans.Count + " times"); }
      if (spans.Count > 0 && tabAt > 0) t.lat.Add(spans[0].a - tabAt);
    }
    if (why.Count > 0 && !File.Exists(dir + "\\first_bad.json")) Process.Start(new ProcessStartInfo(Environment.GetEnvironmentVariable("LK_EXE"), "--cmd \"state " + dir + "\\first_bad.json\"") { UseShellExecute = false, CreateNoWindow = true }).WaitForExit(2000);
    if (why.Count > 0) { if (t.bad.Count < 12) t.bad.Add(how + " -> " + string.Join(", ", why)); File.AppendAllText(dir + "\\bad.txt", name + " | " + how + " -> " + string.Join(", ", why) + "\r\n"); Reset(); }
  }
  /// Alt+Tab with `taps` steps (negative = Shift). gap/hold in ms, stay = pause before Alt goes up.
  static void AltTab(string name, int taps, int hold, int gap, int stay, bool esc, bool? seen, string tag = "") {
    Ready(); double t0 = Now; bool sh = taps < 0; int n = Math.Abs(taps);
    D(ALT); Nap(gap); if (sh) D(SHIFT); double tab = Now;
    for (int i = 0; i < n; i++) { if (i > 0) Nap(gap); Tap(TAB, hold); }
    Nap(stay); IntPtr want; if (esc) { Tap(ESC, 12); want = model[0]; } else want = Commit(taps);
    if (sh) U(SHIFT); U(ALT); Judge(name, tag + "tab x" + taps + " hold" + hold + " gap" + gap + " stay" + stay + (esc ? " esc" : ""), t0, tab, want, seen, Now);
  }
  static void WinTab() { D(WIN); Nap(15); Tap(TAB, 15); Nap(10); U(WIN); }
  static uint HookThread() {
    foreach (ProcessThread t in Process.GetProcessById((int)pid).Threads) { var h = N.OpenThread(0x0800, false, (uint)t.Id); if (h == IntPtr.Zero) continue; IntPtr s; string d = N.GetThreadDescription(h, out s) >= 0 ? Marshal.PtrToStringUni(s) : ""; N.CloseHandle(h); if (d == "keys") return (uint)t.Id; }
    foreach (ProcessThread t in Process.GetProcessById((int)pid).Threads) { var h = N.OpenThread(0x0800, false, (uint)t.Id); if (h == IntPtr.Zero) continue; IntPtr s; string d = N.GetThreadDescription(h, out s) >= 0 ? Marshal.PtrToStringUni(s) : ""; N.CloseHandle(h); if (d == "hooks") return (uint)t.Id; }
    return 0;
  }
  static void Cases(string what, int count) {
    Func<string, bool> on = s => what == "all" || what.Split('+').Contains(s);
    if (what == "look") for (int i = 0; i < count; i++) { Ready(); D(ALT); Nap(30); Tap(TAB, 15); Nap(500); N.R r; N.GetWindowRect(overlay, out r); Console.WriteLine("shown " + shown + " overlay " + r.l + "," + r.t + "," + r.r + "," + r.b + " front " + N.Cls(N.GetForegroundWindow()) + " tops " + string.Join(" ", N.All().Where(Up).Take(6).Select(h => N.Cls(h)))); using (var b = new Bitmap(1920, 1080)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(0, 0, 0, 0, b.Size); b.Save(dir + "\\look" + i + ".png"); } U(ALT); Nap(500); }
    if (on("tap")) for (int i = 0; i < count; i++) AltTab("quick tap", 1, 12, 12, new[] { 0, 5, 15, 30 }[i % 4], false, null);
    if (on("human")) { int saw = 0; for (int i = 0; i < count; i++) { AltTab("ordinary quick tap", 1, 25 + i * 7 % 30, 20, 5 + i * 13 % 65, false, null); lock (spans) if (spans.Count > 0) saw++; Nap(120); } Console.WriteLine("ordinary quick taps where the list appeared: " + saw + " of " + count); }
    if (on("tap2")) for (int i = 0; i < count; i++) { Ready(); IntPtr w = IntPtr.Zero; for (int k = 0; k < 4; k++) { D(ALT); Nap(10); Tap(TAB, 12); Nap(8); U(ALT); w = Commit(1); Nap(20 + 25 * (i % 4)); } Judge("4 quick taps in a row", "gap " + (20 + 25 * (i % 4)), 0, 0, w, null, Now); }
    if (on("hold")) for (int i = 0; i < count; i++) AltTab("held", 1 + i % 4, 20, 90, 400, false, true);
    if (on("shift")) for (int i = 0; i < count; i++) AltTab("Shift+Tab", -(1 + i % 3), 20, 60, 250, false, true);
    if (on("esc")) for (int i = 0; i < count; i++) AltTab("Esc", 1 + i % 3, 15, 50, 40 + 60 * (i % 5), true, null);
    if (on("turn")) for (int i = 0; i < count; i++) { Ready(); D(ALT); Nap(20); double t = Now; Tap(TAB, 15); Nap(60); Tap(TAB, 15); Nap(40); D(SHIFT); Tap(TAB, 15); U(SHIFT); Nap(40); Tap(RIGHT, 15); Nap(30); Tap(LEFT, 15); Nap(200); var w = Commit(1); U(ALT); Judge("change direction", "", 0, t, w, true, Now); }
    if (on("repeat")) for (int i = 0; i < count; i++) { Ready(); D(ALT); Nap(20); double t = Now; int k = 4 + i % 5; for (int j = 0; j < k; j++) { D(TAB); Nap(33); } U(TAB); Nap(150); var w = Commit(k); U(ALT); Judge("Tab held down (auto-repeat)", "x" + k, 0, t, w, true, Now); }
    if (on("mission")) for (int i = 0; i < count; i++) { Ready(); double t = Now; WinTab(); bool s = Until(() => shown, 900); Nap(350); if (i % 2 == 0) WinTab(); else Tap(ESC, 15); Judge("Win+Tab open and close", i % 2 == 0 ? "again" : "esc", 0, t, model[0], true, Now); }
    if (on("winhold")) for (int i = 0; i < count; i++) { Ready(); D(WIN); Nap(20); double t = Now; for (int j = 0; j < 14; j++) { D(TAB); Nap(33); } U(TAB); U(WIN); Nap(500); bool open = shown; int c; lock (spans) c = spans.Count; if (!open || c != 1) { var q = Get("Win+Tab held down"); q.bad.Add("open " + open + " shown " + c + " times"); q.noresult++; } if (shown) Tap(ESC, 15); Judge("Win+Tab held down", "", 0, t, model[0], null, Now); }
    if (on("spam")) for (int i = 0; i < count; i++) { Ready(); double t = Now; int k = 2 + i % 4, g = 30 + 45 * (i % 6); for (int j = 0; j < k; j++) { WinTab(); Nap(g); } Nap(700); if (shown != (k % 2 == 1)) { var q = Get("Win+Tab pressed during the animation"); q.noresult++; q.bad.Add(k + " presses, gap " + g + ": open " + shown); } if (shown) Tap(ESC, 15); Judge("Win+Tab pressed during the animation", "x" + k + " gap" + g, 0, 0, model[0], null, Now); }
    if (on("am")) for (int i = 0; i < count; i++) { Ready(); WinTab(); Until(() => shown, 900); Nap(new[] { 20, 150, 400 }[i % 3]); lock (native) native.Clear(); D(ALT); Nap(20); Tap(TAB, 15); Nap(i % 2 == 0 ? 20 : 250); var w = Commit(1); U(ALT); Judge("Alt+Tab while Mission Control is open", "wait " + new[] { 20, 150, 400 }[i % 3], 0, 0, w, null, Now); }
    if (on("ma")) for (int i = 0; i < count; i++) { Ready(); D(ALT); Nap(20); Tap(TAB, 15); Nap(200); D(WIN); Nap(15); Tap(TAB, 15); Nap(10); U(WIN); Nap(120); U(ALT); Nap(500); if (shown) { Tap(ESC, 15); Judge("Win+Tab while the switcher is open", "mission", 0, 0, model[0], null, Now); } else { Until(() => W.Contains(N.GetForegroundWindow()), 500); var f = N.GetForegroundWindow(); if (W.Contains(f)) { model.Remove(f); model.Insert(0, f); } Judge("Win+Tab while the switcher is open", "switched", 0, 0, model[0], null, Now); } }
    if (on("ctrl")) for (int i = 0; i < count; i++) { Ready(); D(CTRL); D(ALT); Nap(20); double t = Now; Tap(TAB, 15); Nap(250); var w = Commit(1); U(ALT); U(CTRL); Judge("Ctrl+Alt+Tab", "", 0, t, w, true, Now); }
    if (on("x")) for (int i = 0; i < count; i++) { Ready(); N.R r; N.GetWindowRect(model[0], out r); N.mouse_event(0x8001, ((r.r - 30) * 65536 + 32768) / 1920, ((r.t + 18) * 65536 + 32768) / 1080, 0, IntPtr.Zero); Nap(350); double t = Now; WinTab(); bool s = Until(() => shown, 900); Nap(300); if (shown) Tap(ESC, 15); Judge("Win+Tab with the pointer on an X", "", 0, t, model[0], true, Now); N.SetCursorPos(960, 1000); Nap(150); }
    if (on("lost")) for (int i = 0; i < count; i++) { // Windows keeps the release of Alt to itself (admin window, lock screen)
      Ready(); D(ALT); Nap(20); Tap(TAB, 15); Nap(200); var w = Commit(1); Key(ALT, true, true); Judge("release of Alt never arrives", "", 0, 0, w, null, Now); }
    if (on("hang")) for (int i = 0; i < count; i++) { // the front window hangs, then the one we go to
      Ready(); var h = model[i % 2]; N.PostMessage(h, 0x8001, new IntPtr(2600), IntPtr.Zero); Nap(60); double t = Now; D(ALT); Nap(20); Tap(TAB, 15); Nap(250); var w = Commit(1); U(ALT); double rel = Now;
      Nap(400); D(ALT); Nap(20); double t2 = Now; Tap(TAB, 15); bool s = Until(() => shown, 700); Nap(100); Tap(ESC, 15); U(ALT); if (!s) { var q = Get("a window hangs"); q.noresult++; q.bad.Add((i % 2 == 0 ? "front" : "target") + " hangs: second Alt+Tab shows nothing for 700 ms"); }
      Nap(i % 2 == 0 ? 0 : 1600); Judge("a window hangs", i % 2 == 0 ? "front" : "target", 0, t, w, null, rel); Nap(2300); Reset(); }
    if (on("drag")) for (int i = 0; i < count; i++) { // Alt+drag, then Tab while Alt is still down
      Ready(); N.R r; var m = model[0]; N.GetWindowRect(m, out r); int x = (r.l + r.r) / 2, y = (r.t + r.b) / 2; if (i % 2 == 1) N.PostMessage(m, 0x8001, new IntPtr(1500), IntPtr.Zero); D(ALT); Nap(20);
      Action<int, int, uint> mv = (a, b, f) => N.mouse_event(0x8001 | f, (a * 65536 + 32768) / 1920, (b * 65536 + 32768) / 1080, 0, IntPtr.Zero);
      mv(x, y, 0); Nap(10); mv(x, y, 2); for (int k = 0; k < 60; k++) { mv(x + (k % 20) * 4, y + k % 20, 0); Nap(2); } mv(x, y, 0); Nap(5); double t = Now; Tap(TAB, 15); Nap(200); mv(x, y, 4); var w = Commit(1); U(ALT); Judge("Alt+drag, then Tab", i % 2 == 1 ? "hung window" : "", 0, t, w, null, Now); N.SetCursorPos(960, 1000); if (i % 2 == 1) { Nap(1300); Reset(); } }
    if (on("full")) { Ready(); var f = model[0]; N.PostMessage(f, 0x8002, new IntPtr(1), IntPtr.Zero); Nap(5200); int st; N.SHQueryUserNotificationState(out st); Console.WriteLine("full screen window: notification state " + st);
      for (int i = 0; i < count; i++) { if (N.GetForegroundWindow() != f) { Focus(f); Nap(250); } model = Order(); AltTab("over a full-screen window", 1, 15, 20, i % 2 == 0 ? 0 : 250, false, null); }
      N.PostMessage(f, 0x8002, IntPtr.Zero, IntPtr.Zero); Nap(400); Reset(); }
    if (on("lose")) for (int i = 0; i < count; i++) { // the hook is gone, as after Windows dropped it
      Ready(); var pi = new ProcessStartInfo(Environment.GetEnvironmentVariable("LK_EXE"), "--cmd lose-hook") { UseShellExecute = false, CreateNoWindow = true }; Process.Start(pi).WaitForExit(); Nap(300); lock (native) native.Clear();
      D(ALT); Nap(220); double t = Now; Tap(TAB, 20); Nap(250); var w = Commit(1); U(ALT); Judge("the keyboard hook is gone", "", 0, t, w, true, Now); }
    if (on("hangm")) for (int i = 0; i < count; i++) { Ready(); N.PostMessage(model[i % 2], 0x8001, new IntPtr(1800), IntPtr.Zero); Nap(60); double t = Now; WinTab(); Until(() => shown, 900); Nap(300); WinTab(); Judge("Win+Tab while a window hangs", i % 2 == 0 ? "front" : "other", 0, t, model[0], true, Now); Nap(1500); Reset(); }
    if (on("own")) for (int i = 0; i < count; i++) { // LaneKit's own Settings window is in front
      Ready(); var se = N.All().FirstOrDefault(h => N.Pid(h) == pid && Up(h) && N.Text(h).Contains("Settings") || N.Pid(h) == pid && Up(h) && N.Text(h).Contains("Pengaturan"));
      if (se == IntPtr.Zero) { Console.WriteLine("settings window not found: " + string.Join(", ", N.All().Where(h => N.Pid(h) == pid && Up(h)).Select(N.Text))); break; }
      if (!Focus(se)) { Console.WriteLine("settings window took no focus"); break; } Nap(200); lock (native) native.Clear(); D(ALT); Nap(20); double t = Now; Tap(TAB, 15); Nap(250); U(ALT); Judge("Alt+Tab from LaneKit Settings", "", 0, t, model[0], true, Now); }
    if (on("freeze")) for (int i = 0; i < count; i++) { // LaneKit is starved while keys are typed: Windows throws the hook out
      Ready(); var id = HookThread(); var h = N.OpenThread(2, false, id); if (h == IntPtr.Zero) throw new Stop("hook thread not found");
      N.SuspendThread(h); try { double f = Now; while (Now - f < 7000) { Key(0xE8, false, false); Key(0xE8, true, false); Nap(20); } } finally { N.ResumeThread(h); N.CloseHandle(h); }
      Nap(1500); Reset(); lock (native) native.Clear(); AltTab("after LaneKit was starved", 1, 20, 60, 300, false, true); }
  }
  static void Randoms(int count, string name) {
    int done = 0; while (done < count) {
      int k = rnd.Next(100), hold = rnd.Next(5, 45), gap = rnd.Next(4, 120), stay = rnd.Next(3) == 0 ? 0 : rnd.Next(0, 420);
      if (k < 38) AltTab(name, 1, hold, gap / 2, stay, false, null);
      else if (k < 56) AltTab(name, rnd.Next(2, 7), hold, gap, stay, false, null);
      else if (k < 68) AltTab(name, -rnd.Next(1, 5), hold, gap, stay, false, null);
      else if (k < 78) AltTab(name, rnd.Next(1, 4), hold, gap, stay, true, null);
      else if (k < 90) { Ready(); double t = Now; WinTab(); int w = rnd.Next(0, 600); Nap(w); int e = rnd.Next(3); if (e == 0) WinTab(); else if (e == 1) { Until(() => shown && N.GetForegroundWindow() == overlay, 900); Tap(ESC, 15); } else { WinTab(); Nap(rnd.Next(0, 200)); WinTab(); Nap(rnd.Next(0, 200)); WinTab(); } Judge(name, "mission wait" + w + " end" + e, 0, 0, model[0], null, Now); }
      else if (k < 96) { Ready(); WinTab(); int w = rnd.Next(0, 500); Nap(w); int n = rnd.Next(1, 4); D(ALT); Nap(gap / 3); for (int j = 0; j < n; j++) { Tap(TAB, hold); Nap(gap); } var f = Commit(n); U(ALT); Judge(name, "mission wait" + w + " then tab x" + n, 0, 0, f, null, Now); }
      else { Ready(); IntPtr w = IntPtr.Zero; int n = rnd.Next(2, 6); for (int j = 0; j < n; j++) { D(ALT); Nap(rnd.Next(3, 25)); int c = rnd.Next(1, 3); for (int q = 0; q < c; q++) Tap(TAB, rnd.Next(4, 25)); U(ALT); w = Commit(c); Nap(rnd.Next(5, 140)); } Judge(name, "burst x" + n, 0, 0, w, null, Now); }
      done++; if (rnd.Next(3) == 0) Nap(rnd.Next(0, 200));
      if (done % 100 == 0) Console.WriteLine("  " + done + " / " + count + "  native " + Get(name).native + " stuck " + Get(name).stuck + " wrong " + Get(name).wrong + " flash " + Get(name).flicker);
    }
  }
  static double Pct(List<double> v, double p) { if (v.Count == 0) return -1; var s = v.OrderBy(x => x).ToList(); return Math.Round(s[Math.Min(s.Count - 1, (int)(p * s.Count))], 1); }
  static void Pixels(int count) { // key press until the picture on the screen really changes
    var dc = N.GetDC(IntPtr.Zero); var v = new List<double>();
    for (int i = 0; i < count; i++) { Ready(); int x = 960, y = (int)(1080 * 0.44) - 78; var p0 = N.GetPixel(dc, x, y); D(ALT); Nap(30); double t = Now; D(TAB); double at = -1; while (Now - t < 900) { if (N.GetPixel(dc, x, y) != p0) { at = Now - t; break; } } U(TAB); Nap(200); var w = Commit(1); U(ALT); if (at > 0) v.Add(at); Judge("held (pixel run)", "", 0, 0, w, null, Now); Nap(rnd.Next(100, 250)); }
    Console.WriteLine(string.Format("PIXELS key to picture: n {0} median {1} p95 {2} max {3} ms", v.Count, Pct(v, .5), Pct(v, .95), v.Count > 0 ? Math.Round(v.Max(), 1) : -1));
  }
  [STAThread] static int Main(string[] a) {
    N.SetProcessDpiAwarenessContext(new IntPtr(-4)); N.timeBeginPeriod(1);
    if (a[0] == "idle") { Console.WriteLine((int)N.Idle()); return 0; }
    if (a[0] == "burn") { int secs = int.Parse(a[2]); for (int i = 0; i < int.Parse(a[1]); i++) new Thread(() => { double x = 1; while (T.Elapsed.TotalSeconds < secs) x = Math.Sqrt(x + 3); }) { IsBackground = false }.Start(); return 0; }
    if (a[0] == "windows") {
      var cols = new[] { Color.SteelBlue, Color.SeaGreen, Color.IndianRed };
      for (int i = 0; i < 3; i++) { int k = i; var t = new Thread(() => { var f = new Win { Text = "LKTEST-" + "ABC"[k], StartPosition = FormStartPosition.Manual, BackColor = cols[k] }; f.SetBounds(260 + 120 * k, 160 + 60 * k, 700, 440); Application.Run(f); }); t.SetApartmentState(ApartmentState.STA); t.Start(); Thread.Sleep(150); }
      Thread.Sleep(int.Parse(a[1]) * 1000); Environment.Exit(0);
    }
    var rt = new Thread(() => { var r = new Raw(); r.Listen(); N.SetWinEventHook(3, 3, IntPtr.Zero, front, 0, 0, 0); Application.Run(); }) { IsBackground = true }; rt.SetApartmentState(ApartmentState.STA); rt.Start(); Thread.Sleep(150);
    if (a[0] == "native") { // how fast Windows' own list appears, for comparison
      var dc = N.GetDC(IntPtr.Zero); var v = new List<double>(); rnd = new Random(1);
      for (int i = 0; i < int.Parse(a[1]); i++) { var p0 = N.GetPixel(dc, 960, 540); D(ALT); Nap(30); double t = Now; D(TAB); double at = -1; while (Now - t < 900) { if (N.GetPixel(dc, 960, 540) != p0) { at = Now - t; break; } } U(TAB); Nap(200); Tap(ESC, 15); U(ALT); if (at > 0) v.Add(at); Nap(rnd.Next(400, 600)); }
      Console.WriteLine(string.Format("NATIVE key to picture: n {0} median {1} p95 {2}", v.Count, Pct(v, .5), Pct(v, .95))); return 0;
    }
    if (a[0] == "probe") {
      Func<HashSet<string>> snap = () => new HashSet<string>(N.All().Where(h => N.IsWindowVisible(h) && !N.Cloaked(h)).Select(h => N.Cls(h) + "|" + h));
      var was = N.GetForegroundWindow(); var s0 = snap(); Console.WriteLine("front " + N.Cls(was));
      foreach (var mod in new[] { ALT, WIN }) {
        Key(mod, false, true); Nap(30); Key(TAB, false, true); Nap(20); Key(TAB, true, true); if (mod == WIN) { Nap(20); Key(WIN, true, true); } Nap(700);
        Console.WriteLine((mod == ALT ? "Alt" : "Win") + "+Tab: front " + N.Cls(N.GetForegroundWindow()) + "  new " + string.Join(", ", snap().Except(s0)));
        Key(ESC, false, true); Nap(15); Key(ESC, true, true); if (mod == ALT) Key(ALT, true, true); Nap(700);
      }
      N.SetForegroundWindow(was); return 0;
    }
    pid = uint.Parse(a[1]); dir = a[2]; rnd = new Random(int.Parse(a[4])); int count = int.Parse(a[5]); File.Delete(dir + "\\bad.txt"); File.Delete(dir + "\\first_bad.json");
    W = new IntPtr[3]; foreach (var h in N.All()) { var s = N.Text(h); if (s.StartsWith("LKTEST-")) W["ABC".IndexOf(s[7])] = h; if (N.Pid(h) == pid && s == "LaneKit Overlay") overlay = h; if (IsNative(N.Cls(h)) && Up(h)) before.Add(h); }
    if (overlay == IntPtr.Zero || W.Contains(IntPtr.Zero)) { Console.WriteLine("STOP overlay or test windows not found"); return 2; }
    Point c0; N.GetCursorPos(out c0); N.SetCursorPos(960, 1000);
    new Thread(Watch) { IsBackground = true, Priority = ThreadPriority.Highest }.Start(); Thread.CurrentThread.Priority = ThreadPriority.Highest;
    int code = 0; try { Reset(); if (a[3] == "random") Randoms(count, a.Length > 6 ? a[6] : "random"); else if (a[3] == "pixels") Pixels(count); else Cases(a[3], count); } catch (Stop e) { Console.WriteLine("STOP " + e.Message); code = 3; } finally { AllUp(); stop = true; N.SetCursorPos(c0.X, c0.Y); }
    Console.WriteLine(string.Format("{0,-40}{1,5}{2,8}{3,7}{4,7}{5,7}{6,9}{7,9}{8,7}{9,9}{10,7}", "test", "n", "windows", "stuck", "wrong", "flash", "nothing", "show ms", "p95", "done ms", "p95"));
    foreach (var r in res) { var t = r.Value; Console.WriteLine(string.Format("{0,-40}{1,5}{2,8}{3,7}{4,7}{5,7}{6,9}{7,9}{8,7}{9,9}{10,7}", r.Key, t.n, t.native, t.stuck, t.wrong, t.flicker, t.noresult, Pct(t.lat, .5), Pct(t.lat, .95), Pct(t.settle, .5), Pct(t.settle, .95))); foreach (var b in t.bad.Take(4)) Console.WriteLine("      " + b); }
    Console.WriteLine("watcher slept at most " + Math.Round(maxGap) + " ms"); return code;
  }
}
