# Packs the Python helper into src-tauri/helper, where the installer picks it up.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$helper = Join-Path $root "helper"
$python = Join-Path $helper ".venv\Scripts\python.exe"

if (-not (Test-Path $python)) {
    python -m venv (Join-Path $helper ".venv")
    & $python -m pip install --disable-pip-version-check -r (Join-Path $helper "requirements.txt") pyinstaller pytest
    if ($LASTEXITCODE -ne 0) { throw "Installing the Python packages failed." }
}

Push-Location $helper
try {
    # A folder and not one big .exe: a single file unpacks itself on every start,
    # which is slow and looks suspicious to antivirus programs.
    & $python -m PyInstaller run.py --name 2md-helper --onedir --console --noconfirm `
        --collect-data magika --collect-binaries liteparse --collect-submodules liteparse --log-level WARN `
        --exclude-module tkinter --exclude-module matplotlib --exclude-module IPython --exclude-module pytest
    if ($LASTEXITCODE -ne 0) { throw "PyInstaller failed." }
    # Loads every converter, so this fails when PyInstaller left something out.
    & "dist\2md-helper\2md-helper.exe" convert (Join-Path $root "CHANGELOG.md") | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "The packed helper does not work." }
} finally {
    Pop-Location
}

& $python (Join-Path $root "scripts\collect_licenses.py")
if ($LASTEXITCODE -ne 0) { throw "Collecting the licences failed. Run npm install first." }

$target = Join-Path $root "src-tauri\helper"
if (Test-Path $target) { Remove-Item -Recurse -Force $target }
Copy-Item -Recurse (Join-Path $helper "dist\2md-helper") $target
$size = (Get-ChildItem -Recurse -File $target | Measure-Object Length -Sum).Sum / 1MB
Write-Output ("Helper ready: {0:N0} MB" -f $size)
