<#
Makes the Windows release zip, build\release\Rust.Recomp.REM3D-v<version>-windows-x64.zip.

The zip holds nothing of the game: no game file, no data, no code made from it, not its icon. Its
rem3d-setup.exe makes all of that on the player's PC from their own copy (setup\src\main.rs), and
its rem3d.exe (launcher\, feature dll) loads the code the setup compiled. This script refuses a
file that isn't on its list.

  .\package.ps1 [-LlvmMingw <llvm-mingw folder>] [-RealEsrgan <folder>] [-Out <folder>]

-Out: another folder than build\release, for a trial package that leaves a published one alone.

Needs what build.ps1 needs, a dev build made with .\build.ps1 -Recompile (port\code: the
compiler's trimmed headers and libraries are those its C uses), Python 3 (.venv) and an
llvm-mingw (UCRT, x86_64 host: https://github.com/mstorsjo/llvm-mingw/releases), whose clang and
lld go into the zip, trimmed (tools\release\trim-llvm-mingw.py). Its folder: -LlvmMingw, else
%LLVM_MINGW%.

-RealEsrgan: the unzipped portable realesrgan-ncnn-vulkan for Windows (v0.2.5.0,
https://github.com/xinntao/Real-ESRGAN/releases), else %REALESRGAN%, else C:\tools\realesrgan. Only
what the setup runs goes into the zip, each file checked by its SHA-256.

libusb-1.0.dll, for a Switch 2 Pro controller over USB: libusb's Windows release (1.0.30,
https://github.com/libusb/libusb/releases) unpacked into build\libusb before building rem3d.exe
(.cargo\config.toml), checked by its SHA-256.
#>
param(
    [string]$LlvmMingw = $env:LLVM_MINGW,
    [string]$RealEsrgan = $(if ($env:REALESRGAN) { $env:REALESRGAN } else { 'C:\tools\realesrgan' }),
    [string]$Out
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot

function Invoke-Step([string]$what, [scriptblock]$run) {
    Write-Host "== $what" -ForegroundColor Cyan
    # cargo reports on stderr, which Windows PowerShell takes for an error when the output is redirected
    $ErrorActionPreference = 'Continue'
    & $run
    $ErrorActionPreference = 'Stop'
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
}

function Get-Version([string]$manifest) {
    $m = Select-String -LiteralPath $manifest -Pattern '^version = "(.+)"' | Select-Object -First 1
    if (-not $m) { throw "no version in $manifest" }
    $m.Matches[0].Groups[1].Value
}

$version = Get-Version "$root\launcher\Cargo.toml"
$setupVersion = Get-Version "$root\setup\Cargo.toml"
if ($version -ne $setupVersion) {
    throw "launcher\Cargo.toml is $version, setup\Cargo.toml ${setupVersion}: they check that they are from the same release, keep them the same"
}
if (-not $LlvmMingw -or -not (Test-Path -LiteralPath "$LlvmMingw\bin\clang-target-wrapper.exe")) {
    throw "no llvm-mingw folder: pass -LlvmMingw <folder> or set LLVM_MINGW (https://github.com/mstorsjo/llvm-mingw/releases, a ucrt-x86_64 zip)"
}
if (-not (Test-Path -LiteralPath "$root\port\code\entries.c")) {
    throw "no port\code: run .\build.ps1 -Recompile first (the compiler is trimmed to what its C uses)"
}
# what upscales the textures (setup\src\textures.rs): these files of that release and no others
$upscaler = [ordered]@{
    'realesrgan-ncnn-vulkan.exe'     = '07e49f7cbb4ede01ae4dd4c399d3a7e5846e3d2085c3128eff881e55cb7b1a0c'
    'vcomp140.dll'                   = '8f72ef2e483465444b2059fc6744d6cb22cd8d8a27f6fa56befd2a42dcd0f78b'
    'models\realesrgan-x4plus.bin'   = '713ee713b0353afaa27976f0563a64a5043bd70b9bd8936c2e26e25ebcdbcddf'
    'models\realesrgan-x4plus.param' = '35330ececcea33b6c397a72548e788d5d53becee4734c50b7fada36e89f10a86'
}
foreach ($file in $upscaler.Keys) {
    if (-not (Test-Path -LiteralPath "$RealEsrgan\$file") -or (Get-FileHash -Algorithm SHA256 -LiteralPath "$RealEsrgan\$file").Hash -ne $upscaler[$file]) {
        throw "$RealEsrgan\$file is missing or isn't the expected one: give the folder of the portable realesrgan-ncnn-vulkan (v0.2.5.0) with -RealEsrgan"
    }
}
# what SDL loads beside rem3d.exe for a Switch 2 Pro over USB: the DLL of libusb 1.0.30's release
$libusb = "$root\build\libusb\VS2022\MS64\dll\libusb-1.0.dll"
if (-not (Test-Path -LiteralPath $libusb) -or (Get-FileHash -Algorithm SHA256 -LiteralPath $libusb).Hash -ne '7cbf37e76dae9c840c7e8dbf7348ee8897dcc86c8ba45e46ada60b89411569f7') {
    throw "$libusb is missing or isn't the expected one: unpack libusb-1.0.30.7z (https://github.com/libusb/libusb/releases/tag/v1.0.30) into build\libusb"
}
$python = "$root\.venv\Scripts\python.exe"
if (-not (Test-Path -LiteralPath $python)) { $python = 'python' }

$name = "Rust.Recomp.REM3D-v$version"
$out = if ($Out) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out) } else { "$root\build\release" }
$stage = "$out\$name"
$zip = "$out\$name-windows-x64.zip"
New-Item -ItemType Directory -Force $out | Out-Null

# 1. the programs: rem3d.exe without the game linked in, and the setup. Error messages in them name
# source files: without this PC's folders (and so the user's name), only what comes after them
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$before = $env:CARGO_ENCODED_RUSTFLAGS, $env:CFLAGS, $env:CXXFLAGS
# of two that fit, rustc takes the later one
$env:CARGO_ENCODED_RUSTFLAGS = @("$env:USERPROFILE=~", "$cargoHome=cargo", "$root=rem3d" | ForEach-Object { "--remap-path-prefix=$_" }) -join [char]0x1f
# the same for SDL's C: the function's name instead of the file's (SDL_assert.h leaves SDL_FILE
# to us; Visual Studio's projects take C's flags from C++'s too)
$env:CFLAGS = $env:CXXFLAGS = '/DSDL_FILE=__FUNCTION__'
try {
    Push-Location -LiteralPath "$root\launcher"
    try { Invoke-Step 'build rem3d.exe (feature dll)' { cargo build --release --features dll --target-dir "$out\target" } } finally { Pop-Location }
    Push-Location -LiteralPath "$root\setup"
    try { Invoke-Step 'build rem3d-setup.exe' { cargo build --release --target-dir "$out\target" } } finally { Pop-Location }
} finally { $env:CARGO_ENCODED_RUSTFLAGS, $env:CFLAGS, $env:CXXFLAGS = $before }
$exe = "$out\target\release\rem3d.exe"
$setup = "$out\target\release\rem3d-setup.exe"

# 2. what rem3d_game.dll links against: rem3d.exe's exports, as an import library
$readobj = "$LlvmMingw\bin\llvm-readobj.exe"
$exports = (& $readobj --coff-exports $exe) | Select-String -Pattern '^\s*Name: (\w+)' | ForEach-Object { $_.Matches[0].Groups[1].Value }
if (-not ($exports -contains 'zakuro_frontend_get')) { throw "rem3d.exe exports no zakuro_* functions: was it built with --features dll?" }
$link = "$out\link"
New-Item -ItemType Directory -Force $link | Out-Null
Set-Content -Encoding ascii -LiteralPath "$link\rem3d.def" (@('LIBRARY rem3d.exe', 'EXPORTS') + $exports)
Invoke-Step 'make link\librem3d.a' { & "$LlvmMingw\bin\llvm-dlltool.exe" -m i386:x86-64 -d "$link\rem3d.def" -l "$link\librem3d.a" }

# 3. the compiler, trimmed
Invoke-Step 'trim llvm-mingw' { & $python -I "$root\tools\release\trim-llvm-mingw.py" $LlvmMingw "$root\port\code" "$link\librem3d.a" "$out\clang" }

# 4. the folder that becomes the zip
if (Test-Path -LiteralPath $stage) { Remove-Item -Recurse -Force -LiteralPath $stage }
New-Item -ItemType Directory -Force "$stage\overrides", "$stage\link" | Out-Null
Copy-Item -LiteralPath $exe, $setup -Destination $stage
Copy-Item -LiteralPath "$root\README.md", "$root\LICENSE" -Destination $stage
Copy-Item -LiteralPath $libusb -Destination $stage
# RecompLauncher's file (its Easy Setup runs rem3d-setup.exe, then rem3d.exe), the same one in every system's package
$manifest = "$root\tools\release\recomplauncher.json"
if (-not (Select-String -LiteralPath $manifest -SimpleMatch -Quiet -Pattern "`"$name-linux-x86_64.AppImage`"")) { throw "$manifest names another version's AppImage: it has to say $name-linux-x86_64.AppImage" }
Copy-Item -LiteralPath $manifest -Destination $stage
Copy-Item -LiteralPath "$link\librem3d.a" -Destination "$stage\link"
Copy-Item -Path "$root\overrides\*.c" -Destination "$stage\overrides"
Copy-Item -Recurse -LiteralPath "$out\clang" -Destination "$stage\clang"
New-Item -ItemType Directory -Force "$stage\realesrgan\models" | Out-Null
foreach ($file in $upscaler.Keys) { Copy-Item -LiteralPath "$RealEsrgan\$file" -Destination "$stage\realesrgan\$file" }
Copy-Item -LiteralPath "$root\tools\release\realesrgan-license.txt" -Destination "$stage\realesrgan\LICENSE.txt"
# the list the setup and rem3d.exe tell this release's code by (setup\src\pieces.rs): the version,
# one hash over the compiler's files, and the overrides, so an older release's in the same folder
# are left out
$sums = Get-ChildItem -Recurse -File -LiteralPath "$stage\clang" |
    ForEach-Object { '{0} {1}' -f $_.FullName.Substring($stage.Length + 1).ToLowerInvariant(), (Get-FileHash -Algorithm SHA256 -LiteralPath $_.FullName).Hash }
$sorted = [string[]]$sums
[Array]::Sort($sorted, [StringComparer]::Ordinal)
$sha = [Security.Cryptography.SHA256]::Create()
$clangSum = [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($sorted -join "`n"))).Replace('-', '').ToLowerInvariant()
$overrideNames = Get-ChildItem -File -LiteralPath "$stage\overrides" | ForEach-Object { "override $($_.Name)" }
Set-Content -Encoding ascii -LiteralPath "$stage\link\pieces.txt" (@("version $version", "clang $clangSum") + $overrideNames)
$llvmVersion = [regex]::Match(((& "$out\clang\bin\clang.exe" --version) -join ' '), 'clang version ([\d.]+)').Groups[1].Value
# the fonts egui builds into rem3d.exe come with licences of their own (OFL, Ubuntu Font Licence, ...)
$ErrorActionPreference = 'Continue'
$fonts = cargo metadata --offline --format-version 1 --features dll --manifest-path "$root\launcher\Cargo.toml" 2>$null |
    & $python -I -c "import json,sys; all=json.load(sys.stdin)['packages']; [print(p[k]) for n in ('epaint_default_fonts','sdl3-src') for p in all if p['name']==n for k in ('version','manifest_path')]"
$ErrorActionPreference = 'Stop'
if ($fonts.Count -ne 4) { throw 'epaint_default_fonts and sdl3-src not found in the launcher''s dependencies' }
$sdl = [pscustomobject]@{ version = $fonts[2]; manifest_path = $fonts[3] }
$fonts = [pscustomobject]@{ version = $fonts[0]; manifest_path = $fonts[1] }
New-Item -ItemType Directory -Force "$stage\licenses\egui-fonts" | Out-Null
Copy-Item -Path (Join-Path (Split-Path $fonts.manifest_path) 'fonts\*.txt') -Destination "$stage\licenses\egui-fonts"
Copy-Item -LiteralPath (Join-Path (Split-Path $sdl.manifest_path) 'SDL\LICENSE.txt') -Destination "$stage\licenses\SDL3.txt"
Copy-Item -LiteralPath "$root\tools\release\libusb-license.txt" -Destination "$stage\licenses\libusb.txt"
@"
Third-party software in this release
=====================================

Rust.Recomp.REM3D itself: MIT (LICENSE). Source: https://github.com/albertoha94/Rust.Recomp.REM3D
(overrides\*.c is the port's own C, compiled into the game by the setup.)

No part of Resident Evil: The Mercenaries 3D is included. The game belongs to Capcom;
rem3d-setup.exe recompiles it on your PC from your own copy, into the game\ folder.

clang\            LLVM $llvmVersion clang and lld from llvm-mingw (https://github.com/mstorsjo/llvm-mingw),
                  Apache-2.0 with LLVM exceptions (clang\LICENSE.TXT), with the MinGW-w64
                  headers and runtime libraries (clang\licenses-mingw-w64\).
realesrgan\       Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT), ncnn (BSD-3-Clause)
                  and Microsoft's OpenMP runtime, unchanged from its portable release; the setup
                  upscales the game's textures with it (realesrgan\LICENSE.txt has the licences).
rem3d-setup.exe   includes 3dsrecomp (https://github.com/fearkov/3dsrecomp, MIT), the
                  recompiler, zakuro's texture code (MIT, below), and Rust crates (sha2, rfd, png,
                  flate2, rayon and their dependencies; MIT and/or Apache-2.0).
rem3d.exe         includes zakuro (https://github.com/fearkov/zakuro, MIT), with this port's
                  changes (patches\ in the repository), and the Rust crates listed in the
                  repository's Cargo.lock files, under their own licences (MIT, Apache-2.0,
                  zlib, BSD, ISC and similar permissive licences), among them:
                  - SDL $($sdl.version) (https://github.com/libsdl-org/SDL, zlib licence, built from source), which
                    reads the controllers; its licence in licenses\SDL3.txt.
                  - symphonia (MPL-2.0, unmodified; source: https://github.com/pdeljanov/Symphonia)
                  - egui's built-in fonts, $($fonts.version): Ubuntu Light (Ubuntu Font Licence 1.0),
                    Noto Emoji (SIL OFL 1.1), Hack (MIT/Bitstream Vera) and emoji-icon-font (MIT);
                    licences in licenses\egui-fonts\.
libusb-1.0.dll    libusb 1.0.30 (LGPL-2.1, licenses\libusb.txt), unchanged from its official release
                  (https://github.com/libusb/libusb/releases/tag/v1.0.30, where its source is too);
                  SDL loads it for a Switch 2 Pro controller over USB. Any compatible
                  libusb-1.0.dll can take its place.
link\librem3d.a   the list of functions rem3d.exe gives the game's code (made from rem3d.exe).
link\pieces.txt   the list the setup tells this release's parts by.

The MIT licence of 3dsrecomp and zakuro:

$(Get-Content -Raw -LiteralPath "$root\zakuro\LICENSE")
"@ | Set-Content -Encoding utf8 -LiteralPath "$stage\THIRD-PARTY.txt"

# 5. nothing but what's on the list (nothing of the game can slip in)
$allowed = @(
    '^rem3d\.exe$', '^rem3d-setup\.exe$', '^README\.md$', '^LICENSE$', '^THIRD-PARTY\.txt$', '^recomplauncher\.json$',
    '^realesrgan\\(realesrgan-ncnn-vulkan\.exe|vcomp140\.dll|LICENSE\.txt|models\\realesrgan-x4plus\.(bin|param))$',
    '^link\\librem3d\.a$', '^link\\pieces\.txt$', '^overrides\\[a-z_]+\.c$', '^licenses\\egui-fonts\\[\w.-]+\.txt$', '^licenses\\(SDL3|libusb)\.txt$', '^libusb-1\.0\.dll$',
    '^clang\\LICENSE\.TXT$', '^clang\\licenses-mingw-w64\\COPYING[\w.-]*$',
    '^clang\\bin\\[\w.+-]+\.(exe|dll|cfg)$',
    '^clang\\include\\[\w\\/.+-]+\.(h|inl)$', '^clang\\x86_64-w64-mingw32\\(include\\[\w\\/.+-]+\.(h|inl)|lib\\[\w.+-]+\.(a|o))$',
    '^clang\\lib\\clang\\\d+\\(include\\[\w\\/.+-]+\.(h|inl)|lib\\windows\\[\w.+-]+\.a)$'
)
$files = Get-ChildItem -Recurse -File -LiteralPath $stage | ForEach-Object { $_.FullName.Substring($stage.Length + 1) }
$strays = $files | Where-Object { $path = $_; -not ($allowed | Where-Object { $path -match $_ }) }
if ($strays) { throw "not on the list of what a release may hold:`n  $($strays -join "`n  ")" }
$tracked = git -C $root ls-files overrides
foreach ($overrideFile in Get-ChildItem -LiteralPath "$stage\overrides") {
    if ($tracked -notcontains "overrides/$($overrideFile.Name)") { Write-Host "note: overrides\$($overrideFile.Name) isn't in git yet" -ForegroundColor Yellow }
}
# the game's code is never linked in, nor its icon: rem3d.exe looks its tables up in game\rem3d_game.dll
$bytes = [IO.File]::ReadAllBytes("$stage\rem3d.exe")
$text = [Text.Encoding]::ASCII.GetString($bytes)
if (-not $text.Contains('rem3d_game.dll')) { throw 'rem3d.exe is not the dll build' }
if (-not $text.Contains('libusb-1.0.dll')) { throw "rem3d.exe was built without libusb: delete $out\target and run this again" }
foreach ($program in 'rem3d.exe', 'rem3d-setup.exe') {
    $strings = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$stage\$program")).Replace('/', '\')
    foreach ($folder in $env:USERPROFILE, $cargoHome, $root) {
        if ($strings.IndexOf($folder, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$program names this PC's folder ${folder}: delete $out\target and run this again" }
    }
}
# (their icon is ours, tools\release\rem3d.ico, compared byte for byte: another one would be the game's)
Invoke-Step 'check the programs'' icon' { & $python -I "$root\tools\release\exe-icon.py" "$root\tools\release\rem3d.ico" "$stage\rem3d.exe" "$stage\rem3d-setup.exe" }

# 6. the zip, and its list
if (Test-Path -LiteralPath $zip) { Remove-Item -Force -LiteralPath $zip }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [IO.Compression.CompressionLevel]::Optimal, $false)
$list = Get-ChildItem -Recurse -File -LiteralPath $stage | Sort-Object FullName | ForEach-Object {
    '{0,12:N0}  {1}' -f $_.Length, $_.FullName.Substring($stage.Length + 1)
}
Set-Content -Encoding utf8 -LiteralPath "$out\$name-windows-x64-files.txt" $list
$size = (Get-Item -LiteralPath $zip).Length
Write-Host ("made {0} ({1:N1} MB, {2} files; the list: {3})" -f $zip, ($size / 1MB), $files.Count, "$out\$name-windows-x64-files.txt") -ForegroundColor Green
