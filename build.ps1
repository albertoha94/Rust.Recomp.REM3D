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
  .\build.ps1 -Symbols      only re-extract the code and rebuild build\symbols.csv (seconds)

Needs: Rust, 3dsrecomp (cargo install), LLVM clang + llvm-ar, Python 3.
#>
param(
    [switch]$Recompile,
    [switch]$Symbols,
    [switch]$Overrides,
    [string]$Rom = "$PSScriptRoot\File\Resident Evil - The Mercenaries 3D (USA) (En,Fr) (Rev 1).cci"
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot

function Invoke-Step([string]$what, [scriptblock]$run) {
    Write-Host "== $what" -ForegroundColor Cyan
    & $run
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
}

if (-not (Test-Path $Rom)) { throw "no game at $Rom; pass -Rom <path to the .cci>" }

# python tools: a venv in the project with capstone
$python = "$root\.venv\Scripts\python.exe"
if (-not (Test-Path $python)) {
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
if (-not (Test-Path "$romfs\.extracted")) {
    Invoke-Step 'extract the data files (RomFS)' { & $python -I "$root\tools\romfs.py" $Rom $romfs }
    Set-Content -Encoding ascii "$romfs\.extracted" (Split-Path -Leaf $Rom)
}

if ($Recompile -or -not (Test-Path "$root\port\code\librecomp.a")) {
    $env:CC = 'C:\Program Files\LLVM\bin\clang.exe'
    $env:AR = 'C:\Program Files\LLVM\bin\llvm-ar.exe'
    $args3ds = @('port', $Rom, "$root\port", '--name', 'rem3d', '--zakuro', "$root\zakuro")
    if (Get-ChildItem "$root\overrides\*.c" -ErrorAction SilentlyContinue) {
        $args3ds += @('--overrides', "$root\overrides")
    }
    Invoke-Step 'recompile the game with 3dsrecomp' { 3dsrecomp @args3ds }
    # 3dsrecomp writes the zakuro path as \\?\D:\..., which TOML can't read; use a plain one
    $manifest = "$root\port\Cargo.toml"
    $zakuro = ("$root\zakuro\crates\zakuro" -replace '\\', '/')
    (Get-Content $manifest) -replace '^zakuro = .*', "zakuro = { path = `"$zakuro`" }" |
        Set-Content -Encoding utf8 $manifest
}

if ($Overrides -and -not $Recompile) {
    # same flags 3dsrecomp builds them with
    $clang = 'C:\Program Files\LLVM\bin\clang.exe'
    $ar = 'C:\Program Files\LLVM\bin\llvm-ar.exe'
    $code = "$root\port\code"
    foreach ($c in Get-ChildItem "$root\overrides\*.c") {
        $o = Join-Path $code ($c.BaseName + '.o')
        Invoke-Step "compile $($c.Name)" { & $clang -O2 -ffp-contract=off -fno-math-errno -w -I $code -c $c.FullName -o $o }
        Invoke-Step "update librecomp.a with $($c.BaseName).o" { & $ar r "$code\librecomp.a" $o }
    }
}

# the launcher (launcher\) links port\code\librecomp.a with zakuro into rem3d.exe
Push-Location "$root\launcher"
try { Invoke-Step 'build rem3d.exe' { cargo build --release } } finally { Pop-Location }
Write-Host "built $root\launcher\target\release\rem3d.exe" -ForegroundColor Green
