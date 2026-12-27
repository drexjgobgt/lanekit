# Builds the download for a GitHub release and its checksum: LaneKit-Setup.exe when the
# compiler of Inno Setup is given (jrsoftware.org, or the NuGet package Tools.InnoSetup), else a zip.
#   .\tools\release.ps1 -Out C:\somewhere -Iscc C:\inno\ISCC.exe
# The C runtime is linked in, so the program needs nothing else installed.
# Folder names of the PC that builds it are replaced, so they do not end up inside.
param([Parameter(Mandatory)][string]$Out, [string]$Iscc)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$app = Join-Path $root 'app'
$target = 'x86_64-pc-windows-msvc'
$version = ([regex]'(?m)^version = "(.+?)"').Match([IO.File]::ReadAllText("$app\Cargo.toml")).Groups[1].Value
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$Out = [IO.Path]::GetFullPath($Out)
$name = "lanekit-$version-windows-x64"
$stage = Join-Path $Out $name
if (Test-Path $stage) { throw "$stage already exists" }
New-Item -ItemType Directory -Force $stage | Out-Null

$sep = [string][char]0x1f
$old = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = @(
    '-Ctarget-feature=+crt-static'
    "--remap-path-prefix=$cargoHome=cargo"
    "--remap-path-prefix=$root=lanekit"
    "--remap-path-prefix=$Out\build=build"
    '-Clink-arg=/PDBALTPATH:lanekit.pdb'
) -join $sep
Push-Location $app
try {
    cargo build --release --locked --target $target --target-dir "$Out\build"
    if ($LASTEXITCODE) { throw 'build failed' }

    # Licences of everything that is compiled in.
    $text = New-Object Text.StringBuilder
    [void]$text.AppendLine("LaneKit contains the open source packages below, each under its own licence.`r`nWhere a package offers a choice, LaneKit uses it under Apache-2.0. A few packages ship no licence file:`r`ntheir name, licence and address are listed, and the full texts of Apache-2.0 and BSL-1.0 are further down.`r`n")
    $missing = @()
    $crates = cargo tree --locked -e normal --target $target --prefix none -f '{p}|{l}|{r}' | Sort-Object -Unique
    foreach ($line in $crates) {
        $f = $line -replace ' \(\*\)$' -split '\|'
        if ($f[0] -notmatch '^(\S+) v(\S+)$') { continue }
        $id = "$($Matches[1])-$($Matches[2])"
        $dir = Get-Item "$cargoHome\registry\src\*\$id" | Select-Object -First 1
        [void]$text.AppendLine(('=' * 78) + "`r`n$id`r`nLicence: $($f[1])`r`n$($f[2])`r`n")
        $files = @(Get-ChildItem $dir.FullName -Recurse -File | Where-Object { $_.Name -match '^(LICEN[SC]E|COPYING|NOTICE|OFL|UFL)' -and $_.Extension -notin '.rs', '.html' })
        if (-not $files) { $missing += "$id ($($f[1]))" }
        foreach ($x in $files) { [void]$text.AppendLine("--- $($x.Name)`r`n" + [IO.File]::ReadAllText($x.FullName) + "`r`n") }
    }
    [IO.File]::WriteAllText("$stage\THIRD-PARTY-LICENSES.txt", $text.ToString())
    if ($missing) { "No licence file in the package: $($missing -join ', ')" }
} finally {
    Pop-Location
    $env:CARGO_ENCODED_RUSTFLAGS = $old
}
$exe = "$Out\build\$target\release\lanekit.exe"
$inside = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($exe))
foreach ($bad in $env:USERPROFILE, 'VCRUNTIME140') { if ($inside.IndexOf($bad, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$bad is still inside the program" } }
Copy-Item $exe $stage
Copy-Item "$app\assets\wallpapers" $stage -Recurse
Copy-Item "$root\LICENSE" "$stage\LICENSE.txt"
if ($Iscc) {
    $file = 'LaneKit-Setup.exe'
    & $Iscc /Q "/DVersion=$version" "/DStage=$stage" "/DOut=$Out" "$PSScriptRoot\setup.iss"
    if ($LASTEXITCODE) { throw 'setup failed' }
} else {
    $file = "$name.zip"
    # Windows' own tar writes paths every unzip program reads; Compress-Archive uses backslashes.
    & "$env:SystemRoot\System32\tar.exe" -a -c -f "$Out\$file" -C $Out $name
    if ($LASTEXITCODE) { throw 'zip failed' }
}
$hash = (Get-FileHash "$Out\$file" -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$Out\SHA256SUMS.txt", "$hash  $file`n")
"$hash  $Out\$file"
