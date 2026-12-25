@echo off
setlocal
cd /d "%~dp0"
title PC Remote Agent

set "PY=.venv\Scripts\python.exe"
if not exist "%PY%" (
    echo [PC Remote] First run: creating Python environment and installing dependencies...
    where py >nul 2>nul
    if errorlevel 1 (
        echo Python launcher "py" was not found. Install Python 3.11 or newer from python.org first.
        pause
        exit /b 1
    )
    py -m venv .venv
    if errorlevel 1 goto :fail
    "%PY%" -m pip install --no-cache-dir --disable-pip-version-check -r requirements.txt
    if errorlevel 1 goto :fail
)

"%PY%" -m pc_remote_agent %*
if errorlevel 1 (
    echo.
    echo The agent stopped with an error. Read the message above.
    pause
)
endlocal
exit /b 0

:fail
echo.
echo Setup failed. Check your internet connection and try again.
pause
exit /b 1
