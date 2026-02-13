$ErrorActionPreference = "Stop"
$pythonUrl = "https://www.python.org/ftp/python/3.10.11/python-3.10.11-embed-amd64.zip"
$pipUrl = "https://bootstrap.pypa.io/get-pip.py"
$envDir = "python_env"
$zipPath = "python.zip"
$getPipPath = "get-pip.py"

Write-Host "Downloading Portable Python 3.10..."
Invoke-WebRequest -Uri $pythonUrl -OutFile $zipPath

Write-Host "Extracting Python..."
if (Test-Path $envDir) { Remove-Item -Path $envDir -Recurse -Force }
Expand-Archive -Path $zipPath -DestinationPath $envDir -Force

Write-Host "Enabling pth file import..."
# We need to uncomment 'import site' in the ._pth file to enable pip
$pthFile = Get-ChildItem -Path $envDir -Filter "*._pth" | Select-Object -ExpandProperty FullName
(Get-Content $pthFile) | ForEach-Object { 
    if ($_ -match "#import site") { "import site" } else { $_ } 
} | Set-Content $pthFile

Write-Host "Downloading pip..."
Invoke-WebRequest -Uri $pipUrl -OutFile $getPipPath

Write-Host "Installing pip..."
& ".\$envDir\python.exe" $getPipPath

Write-Host "Installing dependencies on portable python..."
& ".\$envDir\python.exe" -m pip install -r requirements.txt
& ".\$envDir\python.exe" -m pip install demucs

Write-Host "Cleaning up..."
Remove-Item -Path $zipPath -Force
Remove-Item -Path $getPipPath -Force

Write-Host "Portable Python Setup Complete."
