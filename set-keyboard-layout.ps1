# Sets zakuro's controls for RE: The Mercenaries 3D:
#   keyboard: PC shooter style (WASD move, J/K/U/I face buttons, Space = R, Shift = L)
# Close zakuro / rem3d.exe first: they save settings on exit and would overwrite this.
$running = Get-Process zakuro, rem3d -ErrorAction SilentlyContinue
if ($running) { Write-Host "Close the game first (zakuro / rem3d is running)."; exit 1 }

$path = Join-Path $env:APPDATA 'zakuro\settings.toml'
if (-not (Test-Path $path)) { Write-Host "No settings file at $path; start the game once, close it, then run this again."; exit 1 }
Copy-Item $path "$path.before-layout" -Force

$sections = @{
    keys = [ordered]@{
        circle_up = 'KeyW'; circle_left = 'KeyA'; circle_down = 'KeyS'; circle_right = 'KeyD'
        a = 'KeyJ'; b = 'KeyK'; x = 'KeyU'; y = 'KeyI'
        r = 'Space'; l = 'ShiftLeft'
        zl = 'KeyQ'; zr = 'KeyE'
        up = 'ArrowUp'; down = 'ArrowDown'; left = 'ArrowLeft'; right = 'ArrowRight'
        start = 'Enter'; select = 'Backspace'
        c_up = 'KeyT'; c_down = 'KeyG'; c_left = 'KeyF'; c_right = 'KeyH'
    }
}

$current = $null
$out = foreach ($line in (Get-Content $path)) {
    if ($line -match '^\s*\[(.+)\]\s*$') { $current = $Matches[1] }
    $map = if ($current) { $sections[$current] } else { $null }
    if ($map -and $line -match '^\s*(\w+)\s*=' -and $map.Contains($Matches[1])) {
        "$($Matches[1]) = `"$($map[$Matches[1]])`""
    } else { $line }
}
$utf8 = New-Object System.Text.UTF8Encoding $false
[System.IO.File]::WriteAllLines($path, [string[]]$out, $utf8)

Write-Host "Updated $path (backup: settings.toml.before-layout)"
foreach ($name in 'keys') {
    Select-String -Path $path -Pattern "^\[$name\]" -Context 0,22 | ForEach-Object { $_.Line; $_.Context.PostContext | Where-Object { $_ -match '=' } }
}
