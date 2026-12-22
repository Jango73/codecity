@echo off
setlocal

set "HERE=%~dp0..\.."
for %%I in ("%HERE%") do set "HERE=%%~fI"

where cargo >nul 2>&1
if errorlevel 1 (
  if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
  )
)

where cargo >nul 2>&1
if errorlevel 1 (
  where winget >nul 2>&1
  if not errorlevel 1 (
    winget install --id Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements
  ) else (
    echo Rust/cargo is required but missing. Install rustup from https://rustup.rs 1>&2
    exit /b 1
  )
  if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
)

where cargo >nul 2>&1
if errorlevel 1 (
  echo Rust/cargo installation failed or shell restart required 1>&2
  exit /b 1
)

cargo fetch --manifest-path "%HERE%\Cargo.toml"
if errorlevel 1 exit /b 1

echo Dependencies fetched for %HERE%\Cargo.toml
exit /b 0
