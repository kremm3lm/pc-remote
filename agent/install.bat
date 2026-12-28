@echo off
setlocal
cd /d "%~dp0"

if not exist "pc-remote-agent.exe" (
    echo pc-remote-agent.exe was not found next to install.bat.
    echo Build pc-remote-agent.exe next to install.bat first, or use PC-Remote-Setup.exe from the release.
    pause
    exit /b 1
)

echo Installing PC Remote Agent for this Windows user...
echo.
"pc-remote-agent.exe" --install
set "CODE=%ERRORLEVEL%"
echo.
if not "%CODE%"=="0" (
    echo Installation finished with a problem ^(code %CODE%^).
) else (
    echo Done. PC Remote Agent will open automatically when you sign in to Windows.
)
pause
endlocal & exit /b %CODE%
