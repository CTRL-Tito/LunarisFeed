$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$output = Join-Path $project 'release'
New-Item -ItemType Directory -Force -Path $output | Out-Null
Copy-Item -LiteralPath (Join-Path $project 'src-tauri/target/release/lunaris-feed.exe') -Destination (Join-Path $output 'LunarisFeed-portable.exe') -Force
