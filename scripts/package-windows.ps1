# Build the Windows download: target\package\cosmos-engine-<version>-windows-x64.zip
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\package-windows.ps1
#
# Works from a clean checkout with the Rust toolchain and the Visual Studio C++
# build tools. The first run also installs cargo-about under target\package.
# Nothing is published, and target\release is not touched.
#
# -Label candidate-1 puts that into the zip's name: nobody takes it for the release.
# -Out FOLDER puts it all somewhere else. The planets' maps and the known asteroids
# are taken from COSMOS_MAPS and COSMOS_ASTEROID_FILE if these are set.
param([string]$Label = '', [string]$Out = '')

$ErrorActionPreference = 'Stop'
$AboutVersion = '0.9.3'
$Target = 'x86_64-pc-windows-msvc'
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
if (-not $Out) { $Out = Join-Path $Root 'target\package' }
$Build = Join-Path $Out 'build'
New-Item -ItemType Directory -Force $Out | Out-Null

# Cargo reports progress on standard error, which must not stop the script.
function Invoke-Checked([string]$What, [scriptblock]$Command) {
    Write-Host "== $What"
    $ErrorActionPreference = 'Continue'
    & $Command 2>&1 | ForEach-Object { Write-Host "$_" }
    if ($LASTEXITCODE -ne 0) { throw "$What failed (exit $LASTEXITCODE)" }
}
function Read-Text([string]$Path) { [IO.File]::ReadAllText($Path) }

$Version = [regex]::Match((Read-Text "$Root\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
$Name = "cosmos-engine-$Version$(if ($Label) { "-$Label" })-windows-x64"
$CargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$Sysroot = (& rustc --print sysroot).Trim()

# --- The program -----------------------------------------------------------
# * The Visual C++ runtime is linked in, because a clean Windows does not have
#   VCRUNTIME140.dll. The C library (sin, cos) stays Windows' own, the one every
#   other build of this project uses.
# * This machine's folders are left out of the panic messages and the PDB path.
$flags = @(
    '-Ctarget-feature=+crt-static'
    '-Clink-arg=/NODEFAULTLIB:libucrt.lib'
    '-Clink-arg=/DEFAULTLIB:ucrt.lib'
    '-Clink-arg=/PDBALTPATH:%_PDB%'
    # The last match wins, so the most specific folder comes last.
    "--remap-path-prefix=$HOME=home"
    "--remap-path-prefix=$Sysroot=rust"
    "--remap-path-prefix=$CargoHome=cargo"
    "--remap-path-prefix=$Root=cosmos-engine"
)
$previous = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
try {
    Invoke-Checked 'build the viewer' {
        cargo build --release --locked -p cosmos-viewer --features package --target $Target --target-dir $Build
    }
}
finally { $env:CARGO_ENCODED_RUSTFLAGS = $previous }
$Exe = Join-Path $Build "$Target\release\cosmos-viewer.exe"

$text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($Exe))
foreach ($bad in $HOME, $HOME.Replace('\', '/'), $env:USERNAME, 'VCRUNTIME140.dll') {
    if ($text.IndexOf($bad, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
        throw "the program contains '$bad'"
    }
}

# --- Third-party notices ----------------------------------------------------
$About = Join-Path $Out 'tools\bin\cargo-about.exe'
if (-not (Test-Path $About)) {
    Invoke-Checked "install cargo-about $AboutVersion" {
        cargo install cargo-about --version $AboutVersion --locked --features cli --root (Join-Path $Out 'tools')
    }
}
# The viewer, and the draw shaders inside it, which have their own lock file.
# Cargo refuses to read the shaders' manifest in a git worktree below the main
# checkout, so it reads a copy, with the project's licence beside it.
$Shaders = Join-Path ([IO.Path]::GetTempPath()) "cosmos-draw-$PID"
Copy-Item -Recurse 'shaders\cosmos-draw' $Shaders
Copy-Item 'LICENSE' $Shaders
$texts = [ordered]@{}   # licence text -> crates
$packages = @{}         # name and version -> package
$noText = @{}           # crates whose own licence file was not found
$i = 0
foreach ($job in @(
        @{ Manifest = 'crates\cosmos-viewer\Cargo.toml'; Extra = @('--features', 'package') },
        @{ Manifest = "$Shaders\Cargo.toml"; Extra = @() })) {
    $json = Join-Path $Out "licences-$i.json"
    $i++
    $extra = $job.Extra
    Invoke-Checked "collect the licences: $($job.Manifest)" {
        & $About about generate -c packaging\about.toml -m $job.Manifest --locked --fail --format json -o $json @extra
    }
    $data = Read-Text $json | ConvertFrom-Json
    foreach ($c in $data.crates) { $packages["$($c.package.name) $($c.package.version)"] = $c.package }
    foreach ($l in $data.licenses) {
        $key = "$($l.name)`n$($l.text.Trim())"
        if (-not $texts.Contains($key)) { $texts[$key] = @{} }
        foreach ($u in $l.used_by) {
            $id = "$($u.crate.name) $($u.crate.version)"
            if ($id -like 'cosmos-*') { continue }
            $texts[$key][$id] = $true
            if (-not $l.source_path) { $noText[$id] = $true }
        }
    }
}

Remove-Item -Recurse -Force $Shaders

$rule = '=' * 78
$n = New-Object Text.StringBuilder
function Add([string]$s) { [void]$n.Append($s.Replace("`r`n", "`n").Replace("`n", "`r`n") + "`r`n") }
Add @"
THIRD-PARTY NOTICES

Cosmos Engine itself is under the MIT License (LICENSE.txt), except its star
data, its pictures of the planets and Saturn's ring, its table of what the eye sees
(sections 6 to 8) and its asteroids (KNOWN-ASTEROIDS.txt). It contains the
open-source software and fonts listed here, each under its own licence.

1. Mozilla Public License 2.0: buildid
2. Fonts
3. Licence texts, each with the crates it covers
4. Copyright, author and notice files that crates ship beside their licence
5. Authors of crates that ship no licence file
6. Star data
7. Pictures of the planets
8. Colours of light
9. Sines and logarithms

The Rust standard library's notices are in RUST-LIBRARY-NOTICES.html.
A crate's source code is at https://crates.io/crates/<name>/<version>.
wgpu-hal and cubecl-wgpu have one change each on top, which are described with
their source code in third_party of https://github.com/ZachDeLong/cosmos-engine.

$rule
1. MOZILLA PUBLIC LICENSE 2.0
$rule
"@
$mpl = $texts.Keys | Where-Object { $_ -like 'Mozilla*' } | ForEach-Object { $texts[$_].Keys } | Sort-Object -Unique
foreach ($id in $mpl) {
    $crate, $v = $id -split ' '
    Add "`n$id is used unchanged. Its source code is available under the Mozilla`nPublic License 2.0 from`nhttps://crates.io/api/v1/crates/$crate/$v/download`nand $($packages[$id].repository)`nThe licence text is in section 3."
}

Add "`n$rule`n2. FONTS`n$rule"
Add "`nThe program embeds the fonts below, unchanged, from the epaint_default_fonts`ncrate: Hack Regular, Ubuntu Light, Noto Emoji Regular, emoji-icon-font and`negui-icons."
$fonts = $packages.Values | Where-Object { $_.name -eq 'epaint_default_fonts' }
$fontTexts = Get-ChildItem (Join-Path (Split-Path $fonts.manifest_path) 'fonts') -Filter *.txt
if ($fontTexts.Count -lt 5) { throw 'the licence files of the fonts are missing' }
foreach ($f in $fontTexts) { Add "`n--- $($f.Name)`n`n$((Read-Text $f.FullName).Trim())" }

Add "`n$rule`n3. LICENCE TEXTS`n$rule"
foreach ($key in $texts.Keys | Sort-Object) {
    if ($texts[$key].Count -eq 0) { continue }
    $title, $body = $key -split "`n", 2
    Add "`n--- $title`n`nUsed by:"
    foreach ($id in $texts[$key].Keys | Sort-Object) { Add "  $id  $($packages[$id].repository)" }
    Add "`n$body"
}

Add "`n$rule`n4. COPYRIGHT, AUTHOR AND NOTICE FILES`n$rule"
foreach ($id in $packages.Keys | Sort-Object) {
    if ($id -like 'cosmos-*') { continue }
    $dir = Split-Path $packages[$id].manifest_path
    foreach ($f in Get-ChildItem $dir -File) {
        $wanted = $f.Name -match '^(NOTICE|COPYRIGHT|AUTHORS)' -or ($noText[$id] -and $f.Name -match '^LICEN[SC]E')
        if ($wanted) { Add "`n--- $id, $($f.Name)`n`n$((Read-Text $f.FullName).Trim())" }
    }
}

Add "`n$rule`n5. AUTHORS OF CRATES THAT SHIP NO LICENCE FILE`n$rule`n"
foreach ($id in $noText.Keys | Sort-Object) {
    $p = $packages[$id]
    if (Get-ChildItem (Split-Path $p.manifest_path) -File | Where-Object { $_.Name -match '^LICEN[SC]E' }) { continue }
    $who = if ($p.authors) { ($p.authors -replace '\s*<[^>]*>', '') -join ', ' } else { "the $($p.name) authors" }
    Add "$id  ($($p.license))  Copyright (c) $who`n    $($p.repository)"
}

Add "`n$rule`n6. STAR DATA`n$rule"
Add "`nStar data: Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991),`nvia VizieR, CDS Strasbourg.`n`nThe program contains the positions, magnitudes and colours of 9,096 stars from`nthis catalogue. The MIT License does not cover them. The catalogue states no`nlicence."

# --- The planets' maps --------------------------------------------------------
# Made by examples\planet_maps.rs (docs\PLANET-MAPS.md) and not kept in the
# repository: from COSMOS_MAPS, or from where the tool usually puts them. Only the
# very files that the repository lists are taken.
$Maps = if ($env:COSMOS_MAPS) { $env:COSMOS_MAPS } else { Join-Path $Root 'target\data\maps-ready' }
$listed = Get-Content 'crates\cosmos-viewer\assets\maps.sha256' | Where-Object { $_ } | ForEach-Object {
    $sum, $file = $_ -split '\s+', 2
    $path = Join-Path $Maps $file
    if (-not (Test-Path $path)) { throw "no map $path. docs\PLANET-MAPS.md says how to make it." }
    $is = (Get-FileHash $path -Algorithm SHA256).Hash.ToLower()
    if ($is -ne $sum) { throw "$path is not the map that the repository lists: its SHA-256 is $is, expected $sum" }
    $path
}
Add "`n$rule`n7. PICTURES OF THE PLANETS`n$rule`n"
Add (Read-Text (Join-Path $Root 'crates\cosmos-viewer\assets\MAPS.txt'))

Add "`n$rule`n8. COLOURS OF LIGHT`n$rule"
Add "`nInternational Commission on Illumination (CIE), 2019: Colour-matching functions`nof the CIE 1931 standard colorimetric observer, doi:10.25039/CIE.DS.xvudnb9b,`nhttps://doi.org/10.25039/CIE.DS.xvudnb9b`n`nThe program contains a table made from it, for the light around the black hole.`nChanged: every fifth line, from 380 to 780 nm, zeros at the end of a number`nremoved. The MIT License does not cover the table. The CIE gives its data under`nthe Creative Commons Attribution-ShareAlike 4.0 International licence, without`nany warranty, and the table stays under that licence; the rest of the program`nkeeps its own:`nhttps://creativecommons.org/licenses/by-sa/4.0/`nThe table by itself is crates/cosmos-viewer/assets/cie-1931.csv of`nhttps://github.com/ZachDeLong/cosmos-engine."

Add "`n$rule`n9. SINES AND LOGARITHMS`n$rule"
Add "`nThe numbers in the polynomials for sine, cosine, logarithm, exponential and arc`ntangent (crates/cosmos-core/src/detmath.rs) are those of FreeBSD's msun:`n`nCopyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.`n`nDeveloped at SunPro, a Sun Microsystems, Inc. business.`nPermission to use, copy, modify, and distribute this software is freely granted,`nprovided that this notice is preserved."

# --- The zip ----------------------------------------------------------------
$Stage = Join-Path $Out $Name
$Zip = "$Stage.zip"
foreach ($old in $Stage, $Zip) { if (Test-Path $old) { Remove-Item -Recurse -Force $old } }
New-Item -ItemType Directory $Stage | Out-Null
Copy-Item $Exe (Join-Path $Stage 'cosmos-engine.exe')
# The known asteroids are not in the repo: crates\cosmos-viewer\assets\ASTEROIDS.md
# says how to make them. The Minor Planet Center's text has to go with them.
$Asteroids = if ($env:COSMOS_ASTEROID_FILE) { $env:COSMOS_ASTEROID_FILE } else { Join-Path $Root 'target\data\mpc\known-asteroids.bin' }
$Expected = [regex]::Match((Read-Text (Join-Path $Root 'crates\cosmos-viewer\assets\ASTEROIDS.md')), '`([0-9a-f]{64})` known-asteroids').Groups[1].Value
if (-not (Test-Path $Asteroids)) { throw "$Asteroids is missing" }
if ((Get-FileHash $Asteroids -Algorithm SHA256).Hash.ToLower() -ne $Expected) { throw "$Asteroids is not the file of ASTEROIDS.md, SHA-256 $Expected" }
Copy-Item $Asteroids $Stage
New-Item -ItemType Directory (Join-Path $Stage 'maps') | Out-Null
$listed | ForEach-Object { Copy-Item $_ (Join-Path $Stage 'maps') }
# Text files open in Notepad with a double click.
$utf8 = New-Object Text.UTF8Encoding $true
foreach ($pair in @(@('LICENSE', 'LICENSE.txt'), @('docs\PLAYING.md', 'PLAYING.txt'), @('packaging\KNOWN-ASTEROIDS.txt', 'KNOWN-ASTEROIDS.txt'))) {
    $body = (Read-Text (Join-Path $Root $pair[0])).Replace("`r`n", "`n").Replace("`n", "`r`n")
    [IO.File]::WriteAllText((Join-Path $Stage $pair[1]), $body, $utf8)
}
[IO.File]::WriteAllText((Join-Path $Stage 'THIRD-PARTY-NOTICES.txt'), $n.ToString(), $utf8)
Copy-Item (Join-Path $Sysroot 'share\doc\rust\COPYRIGHT-library.html') (Join-Path $Stage 'RUST-LIBRARY-NOTICES.html')
# Compress-Archive in Windows PowerShell writes backslashes in the names, which
# the zip format does not allow.
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::Open($Zip, 'Create')
try {
    foreach ($file in Get-ChildItem $Stage -File -Recurse) {
        $inside = $file.FullName.Substring($Stage.Length).Replace('\', '/')
        $entry = "$(Split-Path $Stage -Leaf)$inside"
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry)
    }
} finally { $archive.Dispose() }

$hash = (Get-FileHash $Zip -Algorithm SHA256).Hash.ToLower()
Write-Host "`n$Zip`n$((Get-Item $Zip).Length) bytes, SHA-256 $hash"
Write-Host "$($packages.Count) crates in the notices. Built from $(& git rev-parse --short HEAD)$(if (& git status --porcelain) { ' with uncommitted changes' })."
