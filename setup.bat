@echo off
echo ===================================================
echo Setting up Hybrid Environment
echo ===================================================
echo.
echo Phase 1: Installing GUI libraries to your System Python...
echo (This allows the window to appear using your installed python)
pip install -r requirements_gui.txt
echo.
echo Phase 2: Verifying Portable AI Environment...
echo (This ensures the heavy AI processing runs on a compatible engine)
powershell -ExecutionPolicy Bypass -File setup_portable.ps1
echo.
echo Setup Complete!
pause
