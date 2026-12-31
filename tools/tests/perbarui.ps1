# The whole way of an update on this PC: a local server plays GitHub, an old copy from a test setup with its
# own id and folder finds the new version, says so, refuses a damaged file, survives a setup that fails,
# then replaces itself and comes back. Your installed LaneKit is not touched. About 2 min, no mouse.
#   -Old and -New: two builds with different versions. -Iscc: the compiler of Inno Setup.
param([string]$Old, [string]$New, [string]$Iscc, [string]$Out)
if (Get-Process lanekit, snapylane, lanekit-update -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
$ErrorActionPreference = 'Stop'; $root = Split-Path (Split-Path $PSScriptRoot)
$dir = "$Out\inst"; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; $own = (Get-ItemProperty $run).LaneKit
$store = "$env:LOCALAPPDATA\LaneKit\update"; $id = '7B1C3F0E-9A56-4B7D-8E21-5C0D9F6A3B42'
if ((Test-Path $dir) -or (Test-Path $store)) { "STOP $dir or $store exists"; return }
$ok = 0; $n = 0
function Check($t, $r, $d = '') { $script:n++; if ($r) { $script:ok++ }; "$(if ($r) { 'PASS' } else { 'FAIL' }) $t $d" }
function Until($sb, $ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { if (& $sb) { return $true }; Start-Sleep -Milliseconds 100 }; $false }
function State { $f = "$Out\state.json"; Remove-Item $f -ErrorAction SilentlyContinue; & "$dir\lanekit.exe" --cmd "state $f" | Out-Null; for ($i = 0; $i -lt 40; $i++) { if (Test-Path $f) { try { $j = Get-Content $f -Raw | ConvertFrom-Json; if ($j) { return $j } } catch {} }; Start-Sleep -Milliseconds 25 } }
$dir = [IO.Path]::GetFullPath($dir)
# the shell and its guardian; the helpers that ask for icons come and go
function Up { @(Get-CimInstance Win32_Process -Filter "Name='lanekit.exe'" | ? { $_.ExecutablePath -eq "$dir\lanekit.exe" -and $_.CommandLine -notmatch '--(ask|icons|gpu|live|still)' }).Count }
Add-Type -Name B -Namespace T -MemberDefinition '[DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string a,string b);[DllImport("user32")]public static extern bool IsWindowVisible(IntPtr h);' -ErrorAction SilentlyContinue
function Bar { [T.B]::IsWindowVisible([T.B]::FindWindow('Shell_TrayWnd', $null)) }
# the same setup under another id, name and folder
New-Item -ItemType Directory -Force "$Out\home\LaneKit", "$Out\srv" | Out-Null
$iss = (Get-Content "$root\tools\setup.iss" -Raw).Replace('{{6E0D1B5C-3B0A-4C57-9E43-1F4B7A2C8D90}', "{{$id}").Replace('{autopf}\LaneKit', '{autopf}\LaneKitTest').Replace('{autoprograms}\LaneKit', '{autoprograms}\LaneKitTest').Replace('{autodesktop}\LaneKit', '{autodesktop}\LaneKitTest').Replace('ValueName: "LaneKit"', 'ValueName: "LaneKitTest"').Replace("'LaneKit', V", "'LaneKitTest', V").Replace("'{#Run}', 'LaneKit')", "'{#Run}', 'LaneKitTest')").Replace('{userappdata}\LaneKit', '{userappdata}\LaneKitTest').Replace('AppName=LaneKit', 'AppName=LaneKitTest').Replace('lzma2/ultra64', 'lzma2/fast')
$iss | Out-File "$root\tools\setup-test.iss" -Encoding utf8
function Build($exe, $v, $to) { $s = "$Out\stage$v"; New-Item -ItemType Directory -Force $s | Out-Null; Copy-Item $exe "$s\lanekit.exe"; & $Iscc /Q "/DVersion=$v" "/DStage=$s" "/DOut=$Out\srv" "/F$to" "$root\tools\setup-test.iss" | Out-Null; if ($LASTEXITCODE) { throw "ISCC $LASTEXITCODE" } }
$vo, $vn = $Old, $New | % { (Get-Item $_).VersionInfo.ProductVersion }
try { Build $Old $vo 'old'; Build $New $vn 'LaneKit-Setup'; 'rebuilt' | Out-File "$Out\stage$vn\rebuilt.txt"; Build $New $vn 'again' } finally { Remove-Item "$root\tools\setup-test.iss" }
Copy-Item "$env:WINDIR\System32\where.exe" "$Out\srv\fails.exe" # runs, does nothing, ends with an error
'good' | Out-File "$Out\srv\mode" -Encoding ascii
$js = @'
const h=require('http'),fs=require('fs'),c=require('crypto'),d=process.argv[2]+'/',log=[];
h.createServer((q,r)=>{const m=fs.readFileSync(d+'mode','utf8').trim();fs.appendFileSync(d+'asked',q.url+' | '+q.headers['user-agent']+' | '+Object.keys(q.headers).sort()+'\n');
if(q.url=='/latest'){if(m=='busy'){r.statusCode=403;return r.end('{}')}const f=m=='fails'?'fails.exe':m=='again'?'again.exe':'LaneKit-Setup.exe',b=fs.readFileSync(d+f);let s=c.createHash('sha256').update(b).digest('hex');if(m=='bad')s='0'.repeat(64);
return r.end(JSON.stringify({tag_name:process.argv[3],draft:false,prerelease:false,assets:[{name:'LaneKit-Setup.exe',browser_download_url:'http://127.0.0.1:18432/'+f,size:b.length,digest:'sha256:'+s}]}))}
r.end(fs.readFileSync(d+q.url.replace(/[^\w.-]/g,'')))}).listen(18432,'127.0.0.1');
'@
$js | Out-File "$Out\srv.js" -Encoding ascii
$srv = Start-Process node -ArgumentList "`"$Out\srv.js`"", "`"$Out\srv`"", "v$vn" -PassThru -WindowStyle Hidden
$env:LANEKIT_HOME = "$Out\home"; $env:LANEKIT_UPDATE_URL = 'http://127.0.0.1:18432/latest'
'{"onboarded":true,"language":"en","hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notifications":false,"notch_visibility":"always_show","live_effect":"petals"}' | Out-File "$Out\home\LaneKit\config.json" -Encoding ascii
function Mode($m) { $m | Out-File "$Out\srv\mode" -Encoding ascii }
function Press { & "$dir\lanekit.exe" --cmd update | Out-Null }
try {
  $p = Start-Process "$Out\srv\old.exe" -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS=`"`" /DIR=`"$dir`"" -PassThru -Wait
  Check 'the old version is installed' ($p.ExitCode -eq 0 -and (Test-Path "$dir\lanekit.exe")); Start-Process "$dir\lanekit.exe"; [void](Until { (State).update } 8000)
  $u = (State).update; Check 'it knows its version and has not asked yet' ($u.version -eq $vo -and $u.state -eq 'unknown') "$($u.state) $($u.version)"
  Mode 'busy'; Press; Check 'a refusal is said in words' (Until { (State).update.state -eq 'error' } 5000) (State).update.error
  Mode 'bad'; Press; Check 'finds the new version' (Until { $s = (State).update; $s.state -eq 'ready' -and $s.version -eq $vn } 5000)
  Check 'the Notch says so once' (Until { (Get-Content "$Out\home\LaneKit\update.json" -Raw | ConvertFrom-Json).told -eq $vn } 9000)
  Press; Check 'a damaged download is not installed' (Until { (State).update.state -eq 'error' } 15000) (State).update.error
  Check 'and nothing of it is left' (-not (Test-Path "$store\*.exe") -and -not (Test-Path "$store\*.part"))
  Mode 'fails'; Press; [void](Until { (State).update.state -ne 'error' } 3000); [void](Until { (State).update.state -eq 'ready' } 5000); $pid0 = @(Get-Process lanekit | ? Path -eq "$dir\lanekit.exe").Id
  if ((State).update.state -eq 'error') { Press; Start-Sleep 1 }; Press
  Check 'a setup that fails leaves LaneKit running' ((Until { (State).update.state -eq 'error' } 30000) -and (Up) -eq 2) (State).update.error
  Mode 'good'; Press; Start-Sleep 1; [void](Until { (State).update.state -eq 'ready' } 5000); $t = [Diagnostics.Stopwatch]::StartNew(); Press
  $new = Until { (Up) -ge 1 -and (Get-Item "$dir\lanekit.exe").Length -eq (Get-Item $New).Length -and (State).update.version -eq $vn } 60000
  Check 'the new version is installed and running' $new "$([int]$t.Elapsed.TotalSeconds) s"
  Start-Sleep 3; Check 'one shell with its guardian, taskbar away' ((Up) -eq 2 -and -not (Bar)) "processes $(Up)"
  Check 'nothing newer now' ((State).update.state -eq 'newest') (State).update.state
  Press; Start-Sleep 2; Check 'its own setup is not offered again' ((State).update.state -eq 'newest') (State).update.state
  Mode 'again'; Press; Check 'a release rebuilt under the same number is found' (Until { (State).update.state -eq 'ready' } 5000) (State).update.version
  Press; Check 'and installed' (Until { (Test-Path "$dir\rebuilt.txt") -and (Up) -eq 2 -and (State).update.state -eq 'newest' } 60000)
  Press; Start-Sleep 2; Check 'once' ((State).update.state -eq 'newest') (State).update.state
  Check 'sign-in entries untouched' (((Get-ItemProperty $run).LaneKit -eq $own) -and -not (Get-ItemProperty $run).LaneKitTest)
  [void](Until { -not (Test-Path "$store\*") } 50000); Check 'the download is cleaned up' (-not (Test-Path "$store\*"))
  Get-Content "$Out\srv\asked" | Select-Object -Unique
} finally {
  if (Up) { & "$dir\lanekit.exe" --cmd quit | Out-Null; Start-Sleep 2 }
  Check 'the taskbar is back' (Bar)
  if (Test-Path "$dir\unins000.exe") { Start-Process "$dir\unins000.exe" -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait; Start-Sleep 2 }
  Stop-Process -Id $srv.Id -ErrorAction SilentlyContinue; Remove-Item $store -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item Env:LANEKIT_HOME, Env:LANEKIT_UPDATE_URL; "own sign-in entry: $((Get-ItemProperty $run).LaneKit)"; "$ok/$n passed"
}
