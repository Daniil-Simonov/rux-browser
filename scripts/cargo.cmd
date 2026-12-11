@echo off
setlocal
pushd "%~dp0.." || exit /b 1
if exist ".tools\rustup\toolchains\stable-x86_64-pc-windows-msvc\bin\cargo.exe" (
  set "PATH=%CD%\.tools\rustup\toolchains\stable-x86_64-pc-windows-msvc\bin;%PATH%"
  set "CARGO_HOME=%CD%\.tools\cargo"
  set "RUSTUP_HOME=%CD%\.tools\rustup"
)
cargo %*
set "rux_exit=%errorlevel%"
popd
exit /b %rux_exit%
