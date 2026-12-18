$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
Push-Location $project
try {
    npm.cmd run tauri -- build --no-bundle --features portable --config src-tauri/tauri.portable.conf.json
    if ($LASTEXITCODE) { throw "Portable build failed" }
} finally {
    Pop-Location
}
$output = Join-Path $project 'release'
New-Item -ItemType Directory -Force -Path $output | Out-Null
Copy-Item -LiteralPath (Join-Path $project 'src-tauri/target/release/lunaris-feed.exe') -Destination (Join-Path $output 'LunarisFeed-portable.exe') -Force
