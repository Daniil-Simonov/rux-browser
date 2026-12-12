$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$tests = Get-ChildItem -LiteralPath tests -Filter '*.mjs' | Select-Object -ExpandProperty FullName
node --test $tests
if ($LASTEXITCODE) {exit $LASTEXITCODE}
Get-ChildItem ui\*.js | ForEach-Object {node --check $_.FullName; if ($LASTEXITCODE) {exit $LASTEXITCODE}}
.\scripts\cargo.cmd fmt
if ($LASTEXITCODE) {exit $LASTEXITCODE}
.\scripts\cargo.cmd fmt -- --check
if ($LASTEXITCODE) {exit $LASTEXITCODE}
.\scripts\cargo.cmd check --locked
if ($LASTEXITCODE) {exit $LASTEXITCODE}
.\scripts\cargo.cmd clippy --locked --all-targets -- -D warnings
if ($LASTEXITCODE) {exit $LASTEXITCODE}
.\scripts\cargo.cmd test --locked
if ($LASTEXITCODE) {exit $LASTEXITCODE}
.\scripts\cargo.cmd build --release --locked --target-dir target/development
if ($LASTEXITCODE) {exit $LASTEXITCODE}
