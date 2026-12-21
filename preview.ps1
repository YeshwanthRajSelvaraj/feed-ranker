
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:Path = "$HOME\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$HOME\.cargo\bin;$env:Path"
cargo +stable-gnu test
if ($LASTEXITCODE) { throw 'Tests failed' }
cargo +stable-gnu build
if ($LASTEXITCODE) { throw 'Build failed' }
.\target\debug\feed-ranker.exe --json --top-k 2000 | Out-File -Encoding ascii docs/feed.json
if ($LASTEXITCODE) { throw 'Simulation failed' }
python -m http.server 8788 --bind 127.0.0.1 --directory docs
