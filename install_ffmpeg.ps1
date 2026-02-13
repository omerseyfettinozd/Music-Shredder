$ErrorActionPreference = "Stop"
$url = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
$zipPath = "ffmpeg.zip"
$destDir = "ffmpeg-temp"
$binDir = "bin"

Write-Host "Downloading FFmpeg from $url..."
Invoke-WebRequest -Uri $url -OutFile $zipPath

Write-Host "Extracting..."
Expand-Archive -Path $zipPath -DestinationPath $destDir -Force

Write-Host "Locating binary..."
$ffmpegPath = Get-ChildItem -Path $destDir -Recurse -Filter "ffmpeg.exe" | Select-Object -ExpandProperty FullName
$ffprobePath = Get-ChildItem -Path $destDir -Recurse -Filter "ffprobe.exe" | Select-Object -ExpandProperty FullName

if (-not $ffmpegPath) {
    Write-Error "Could not find ffmpeg.exe in extracted files."
    exit 1
}

if (-not (Test-Path $binDir)) {
    New-Item -ItemType Directory -Path $binDir | Out-Null
}

Write-Host "Installing to $binDir..."
Copy-Item -Path $ffmpegPath -Destination $binDir -Force
Copy-Item -Path $ffprobePath -Destination $binDir -Force

Write-Host "Cleaning up..."
Remove-Item -Path $zipPath -Force
Remove-Item -Path $destDir -Recurse -Force

Write-Host "FFmpeg installed successfully to $binDir"
