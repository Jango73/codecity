@echo off
setlocal

set "HERE=%~dp0..\.."
for %%I in ("%HERE%") do set "HERE=%%~fI"

where cargo >nul 2>&1
if errorlevel 1 (
  echo Rust/cargo is required but missing 1>&2
  exit /b 1
)

cargo fetch --manifest-path "%HERE%\Cargo.toml"
if errorlevel 1 exit /b 1
cargo build --release --manifest-path "%HERE%\Cargo.toml"
if errorlevel 1 exit /b 1

echo Built %HERE%\target\release\codecity.exe
exit /b 0
