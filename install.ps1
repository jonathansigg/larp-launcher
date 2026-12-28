# Builds larp Launcher and installs it for the current user (Windows).
# Run it again after "git pull" to update. No administrator rights needed.
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo not found. Install Rust (https://rustup.rs) with the MSVC Build Tools first.'
}

cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'The build failed (see above).' }

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$dir = Join-Path $env:LOCALAPPDATA 'Programs\larp Launcher'
$exe = Join-Path $dir 'larp-launcher.exe'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
try {
    Copy-Item -LiteralPath (Join-Path $target 'release\larp-launcher.exe') -Destination $exe -Force
} catch {
    throw "Could not write $exe. Close larp Launcher and run this again. $_"
}

# the name the launcher's uninstaller looks for (src/uninstall.rs, SHORTCUT)
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'larp Launcher.lnk'
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $dir
$shortcut.Save()

Write-Host "Installed: $exe"
Write-Host "Start menu entry: $lnk"
