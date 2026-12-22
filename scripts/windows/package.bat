@echo off
setlocal

set "HERE=%~dp0..\.."
for %%I in ("%HERE%") do set "HERE=%%~fI"

where cargo >nul 2>&1
if errorlevel 1 (
  echo Rust/cargo is required but missing 1>&2
  exit /b 1
)

for /f "tokens=3 delims= " %%V in ('findstr /b "version" "%HERE%\Cargo.toml"') do (
  set "VERSION=%%~V"
  goto :version_done
)
:version_done

set "NAME=codecity-v%VERSION%-windows-%PROCESSOR_ARCHITECTURE%"
set "DIST=%HERE%\dist"
set "STAGE=%DIST%\%NAME%"

cargo build --release --manifest-path "%HERE%\Cargo.toml"
if errorlevel 1 exit /b 1

if exist "%STAGE%" rmdir /s /q "%STAGE%"
mkdir "%STAGE%"
if errorlevel 1 exit /b 1
copy /y "%HERE%\target\release\codecity.exe" "%STAGE%\" >nul
copy /y "%HERE%\README.md" "%STAGE%\" >nul
copy /y "%HERE%\LICENSE" "%STAGE%\" >nul

if exist "%DIST%\%NAME%.zip" del /q "%DIST%\%NAME%.zip"
powershell -NoProfile -Command "Compress-Archive -Path '%STAGE%\*' -DestinationPath '%DIST%\%NAME%.zip' -Force"
if errorlevel 1 exit /b 1

rmdir /s /q "%STAGE%"
echo Packaged %DIST%\%NAME%.zip
exit /b 0
