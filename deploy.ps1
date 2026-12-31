
$AppName = "mouse-debounce"
$BuiltExe = "$PSScriptRoot\target\release\$AppName.exe"
$InstallDir = "$PROGRAMS\$AppName"
$InstalledExe = "$InstallDir\$AppName.exe"
$StartupShortcut = "$([Environment]::GetFolderPath('Startup'))\$AppName.lnk"

# 1. Build the new release binary first (while the old installed one is still running)
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# 2. Stop the running installed instance so we can overwrite it
Stop-Process -Name $AppName -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

# 3. Ensure install directory exists and copy the new exe
New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
Copy-Item -Path $BuiltExe -Destination $InstalledExe -Force

# 4. Create or update the Startup shortcut pointing to the installed copy
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut($StartupShortcut)
$Shortcut.TargetPath = $InstalledExe
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Save()

Copy-Item -Path $StartupShortcut -Destination $InstallDir

# 5. Start the updated app
Start-Process -FilePath $InstalledExe
