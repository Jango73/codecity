@echo off
setlocal

set "HERE=%~dp0..\.."
for %%I in ("%HERE%") do set "HERE=%%~fI"
set "BIN=%HERE%\target\release\codecity.exe"

if not exist "%BIN%" (
  echo release binary missing: %BIN% 1>&2
  echo run scripts\windows\build.bat first 1>&2
  exit /b 1
)

"%BIN%" %*
exit /b %ERRORLEVEL%
