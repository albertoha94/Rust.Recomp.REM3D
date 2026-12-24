<#
Builds the RE: The Mercenaries 3D port.

Every build (but -Symbols) also extracts the game's data files (the RomFS) to build\romfs the
first time; build\romfs\.extracted marks a finished extraction (delete build\romfs to redo it).

  .\build.ps1               rebuild rem3d.exe (after zakuro or Rust changes, ~3 min)
  .\build.ps1 -Recompile    also regenerate and recompile the game's code with 3dsrecomp,
                            with every override in overrides\ (~10 min)
  .\build.ps1 -Overrides    recompile only overrides\*.c into the existing build, then rebuild
                            rem3d.exe (~1 min); adding or removing an override needs
                            -Recompile, since the function table changes
  .\build.ps1 -Textures     only upscale the game's textures into build\textures (some minutes on a
                            graphics card with Vulkan), as the release's setup does; rem3d.exe
                            then uses them, but with --graphics original. A second run goes on
                            where a cut-short one was. -RealEsrgan: the unzipped portable
                            realesrgan-ncnn-vulkan for Windows (v0.2.5.0,
                            https://github.com/xinntao/Real-ESRGAN/releases), else %REALESRGAN%,
                            else C:\tools\realesrgan
  .\build.ps1 -Symbols      only re-extract the code and rebuild build\symbols.csv (seconds)

Needs: Rust, 3dsrecomp (cargo install), LLVM clang + llvm-ar, Python 3, Git, CMake (it builds SDL3,
which reads the controllers), and the zakuro clone
with patches\ applied (README.md, "Installing it"). Each run first checks for the ones it uses.
#>
param(
    [switch]$Recompile,
    [switch]$Symbols,
    [switch]$Overrides,
    [switch]$Textures,
    [string]$RealEsrgan = $(if ($env:REALESRGAN) { $env:REALESRGAN } else { 'C:\tools\realesrgan' }),
    [string]$Rom = "$PSScriptRoot\File\Resident Evil - The Mercenaries 3D (USA) (En,Fr) (Rev 1).cci"
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot

function Invoke-Step([string]$what, [scriptblock]$run) {
    Write-Host "== $what" -ForegroundColor Cyan
    & $run
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
}

# whether a program runs and ends well; the Microsoft Store's python stub is on the PATH but doesn't
function Test-Run([string]$exe, [string[]]$with) {
    $ErrorActionPreference = 'Continue'
    try { & $exe @with 2>&1 | Out-Null; $LASTEXITCODE -eq 0 } catch { $false }
}

if (-not (Test-Path -LiteralPath $Rom)) { throw "no game at $Rom; pass -Rom <path to the .cci>" }

$python = "$root\.venv\Scripts\python.exe"
$clang = 'C:\Program Files\LLVM\bin\clang.exe'
$ar = 'C:\Program Files\LLVM\bin\llvm-ar.exe'
$venvReady = Test-Run $python @('-I', '-c', 'import capstone')
$makeCode = -not $Textures -and ($Recompile -or -not (Test-Path -LiteralPath "$root\port\code\librecomp.a"))

# what this run uses and isn't there, all told at once
$missing = @()
if (-not $venvReady -and -not (Test-Run 'python' @('-c', 'import sys; sys.exit(sys.version_info[0] != 3)'))) {
    $missing += 'Python 3, on the PATH: https://www.python.org/downloads/ (the Microsoft Store''s "python" shortcut is not it)'
}
if (-not $Symbols) {
    if (-not (Test-Run 'cargo' @('--version'))) { $missing += 'Rust (cargo), MSVC toolchain: https://rustup.rs' }
    if (-not $Textures -and -not (Test-Run 'cmake' @('--version'))) { $missing += 'CMake, on the PATH: https://cmake.org/download/ (it builds SDL3, for the controllers)' }
    if ($makeCode -and -not (Get-Command 3dsrecomp -CommandType Application -ErrorAction SilentlyContinue)) {
        $missing += '3dsrecomp: the cargo install command in README.md, step 1'
    }
    if (($makeCode -or $Overrides) -and -not ((Test-Path $clang) -and (Test-Path $ar))) {
        $missing += 'LLVM (clang and llvm-ar) in C:\Program Files\LLVM: https://github.com/llvm/llvm-project/releases'
    }
    if ($Textures -and -not (Test-Path -LiteralPath "$RealEsrgan\realesrgan-ncnn-vulkan.exe")) {
        $missing += "Real-ESRGAN in ${RealEsrgan}: the portable realesrgan-ncnn-vulkan for Windows, unzipped, https://github.com/xinntao/Real-ESRGAN/releases (v0.2.5.0); -RealEsrgan <folder> for another place"
    }
    $git = Test-Run 'git' @('--version')
    if (-not $git) { $missing += 'Git: https://git-scm.com/downloads' }
    if (-not (Test-Path -LiteralPath "$root\zakuro\crates\zakuro\Cargo.toml")) {
        $missing += 'zakuro, cloned inside this folder: the zakuro commands in README.md, step 2'
    } elseif ($git) {
        # each patch is a commit in the clone, with the patch's subject
        $commits = git -C "$root\zakuro" log -n 500 --format=%s
        $lacks = Get-ChildItem -LiteralPath "$root\patches" -Filter *.patch | Where-Object {
            $subject = [regex]::Match([IO.File]::ReadAllText($_.FullName), '(?s)\nSubject: (?:\[PATCH[^\]]*\] )?(.+?)\r?\n(?! )').Groups[1].Value
            $commits -notcontains ($subject -replace '\s+', ' ')
        }
        if ($lacks) {
            $missing += "this port's changes in zakuro ($(($lacks.Name -replace '-.*') -join ', ')): the 'git -C zakuro ... am' command in README.md, step 2; if it has some of them already, delete zakuro\ and redo its commands"
        }
    }
}
if ($missing) {
    Write-Host "missing for this build:`n  - $($missing -join "`n  - ")`nGet them, open a new PowerShell window and run this again." -ForegroundColor Red
    exit 1
}

# python tools: a venv in the project with capstone; made again when an install didn't finish
if (-not $venvReady) {
    Invoke-Step 'create the Python venv' { python -m venv "$root\.venv" }
    Invoke-Step 'install capstone' { & $python -m pip install -q -r "$root\tools\requirements.txt" }
}

Invoke-Step 'extract the code' { & $python -I "$root\tools\extract.py" $Rom "$root\build" }
Invoke-Step 'the game icon' { & $python -I "$root\tools\icon.py" "$root\build" }
Invoke-Step 'recover symbols' { & $python -I "$root\tools\symbols.py" "$root\build" }
if ($Symbols) { return }

# the game's data files, read from disk by the port and our menus; only once, since a finished
# extraction leaves a marker (a cut-short one doesn't, so it runs again over what's there)
$romfs = "$root\build\romfs"
if (-not (Test-Path -LiteralPath "$romfs\.extracted")) {
    Invoke-Step 'extract the data files (RomFS)' { & $python -I "$root\tools\romfs.py" $Rom $romfs }
    Set-Content -Encoding ascii -LiteralPath "$romfs\.extracted" ([IO.Path]::GetFileName($Rom))
}

if ($Textures) {
    Push-Location -LiteralPath "$root\setup"
    try { Invoke-Step 'build rem3d-setup.exe' { cargo build --release } } finally { Pop-Location }
    Invoke-Step 'upscale the textures' { & "$root\setup\target\release\rem3d-setup.exe" --only-textures "$root\build" --upscaler $RealEsrgan }
    return
}

if ($makeCode) {
    $env:CC = $clang
    $env:AR = $ar
    $args3ds = @('port', $Rom, "$root\port", '--name', 'rem3d', '--zakuro', "$root\zakuro")
    if (Get-ChildItem -LiteralPath "$root\overrides" -Filter *.c -ErrorAction SilentlyContinue) {
        $args3ds += @('--overrides', "$root\overrides")
    }
    # 3dsrecomp also takes in %APPDATA%\3dsrecomp\*.hints, which zakuro leaves on a PC that played the
    # game in it; an empty folder instead, so every PC builds the same code
    $appdata = $env:APPDATA
    $env:APPDATA = [IO.Directory]::CreateDirectory("$root\build\empty-appdata").FullName
    try { Invoke-Step 'recompile the game with 3dsrecomp' { 3dsrecomp @args3ds } } finally { $env:APPDATA = $appdata }
    Write-Host 'Ignore the "build it with cargo build" lines above: this script goes on by itself.' -ForegroundColor Cyan
    # 3dsrecomp writes the zakuro path as \\?\D:\..., which TOML can't read; use a plain one
    $manifest = "$root\port\Cargo.toml"
    $zakuro = ("$root\zakuro\crates\zakuro" -replace '\\', '/')
    (Get-Content -LiteralPath $manifest) -replace '^zakuro = .*', "zakuro = { path = `"$zakuro`" }" |
        Set-Content -Encoding utf8 -LiteralPath $manifest
}

if ($Overrides -and -not $Recompile) {
    # same flags 3dsrecomp builds them with
    $code = "$root\port\code"
    foreach ($c in Get-ChildItem -LiteralPath "$root\overrides" -Filter *.c) {
        $o = Join-Path $code ($c.BaseName + '.o')
        Invoke-Step "compile $($c.Name)" { & $clang -O2 -ffp-contract=off -fno-math-errno -w -I $code -c $c.FullName -o $o }
        Invoke-Step "update librecomp.a with $($c.BaseName).o" { & $ar r "$code\librecomp.a" $o }
    }
}

# the launcher (launcher\) links port\code\librecomp.a with zakuro into rem3d.exe
Push-Location -LiteralPath "$root\launcher"
try { Invoke-Step 'build rem3d.exe' { cargo build --release } } finally { Pop-Location }
Write-Host "built $root\launcher\target\release\rem3d.exe" -ForegroundColor Green
