@echo off
setlocal
cd /d "%~dp0"
rem Static CRT, so the EXE also runs on a PC without the Visual C++ runtime.
set "RUSTFLAGS=-C target-feature=+crt-static"
cargo build --release --locked --target-dir target || goto failed
if not exist dist mkdir dist
copy /y target\release\ssx-vtuber-server.exe dist\ >nul || goto failed
echo.
echo Done: %~dp0dist\ssx-vtuber-server.exe
pause
exit /b 0

:failed
echo.
echo Build failed. If the server is still running, close it and try again.
pause
exit /b 1
