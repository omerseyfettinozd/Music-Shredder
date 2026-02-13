$ErrorActionPreference = "Stop"
$projectDir = Get-Location
$zipName = "AudioSeparator_Dist.zip"

Write-Host "Cleaning up project for distribution..."

# Folders to exclude/clean
$exclude = @("__pycache__", "temp", "MusicOutput", ".git", ".vs", "build", "dist")

# Remove temp files if they exist (except python_env!)
if (Test-Path "temp") { Remove-Item -Path "temp" -Recurse -Force }
if (Test-Path "MusicOutput") { Remove-Item -Path "MusicOutput" -Recurse -Force }
Get-ChildItem -Path . -Include "__pycache__" -Recurse | Remove-Item -Recurse -Force

Write-Host "Creating Zip archive..."
if (Test-Path $zipName) { Remove-Item $zipName }

# We want to zip everything EXCEPT specific folders/files
# PowerShell Compress-Archive is a bit simple, so we'll do a selection
$filesToZip = Get-ChildItem -Path . | Where-Object { 
    $_.Name -notin $exclude -and $_.Name -ne $zipName -and $_.Name -ne "prepare_distribution.ps1"
}

Compress-Archive -Path $filesToZip -DestinationPath $zipName

Write-Host "Done! Created $zipName"
Write-Host "You can send this zip file to anyone."
pause
