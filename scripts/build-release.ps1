param([switch]$PortableOnly)
# Build an unsigned release candidate; never install or publish.
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\dev-env.ps1"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
  pnpm --dir "$root\apps\desktop\ui" install --frozen-lockfile
  if ($LASTEXITCODE) { throw "UI install failed" }
  pnpm --dir "$root\apps\desktop\ui" build
  if ($LASTEXITCODE) { throw "UI build failed" }
  node "$root\scripts\third-party-notices.mjs"
  if ($LASTEXITCODE) { throw "Third-party notice generation failed" }
  cargo build --release --locked -p winddesk-desktop --features custom-protocol
  if ($LASTEXITCODE) { throw "Native release build failed" }
  $version = (Get-Content -LiteralPath "$root\apps\desktop\src-tauri\tauri.conf.json" -Raw -Encoding utf8 | ConvertFrom-Json).version
  $out = Join-Path $root "artifacts\v$version"
  $portable = Join-Path $out 'portable'
  New-Item -ItemType Directory -Path $portable -Force | Out-Null
  Copy-Item -LiteralPath "$root\target\release\winddesk-desktop.exe" -Destination (Join-Path $portable 'WindDesk.exe') -Force
  Copy-Item -LiteralPath "$root\LICENSE" -Destination (Join-Path $portable 'LICENSE.txt') -Force
  Copy-Item -LiteralPath "$root\apps\desktop\src-tauri\resources\THIRD_PARTY_NOTICES.txt" -Destination (Join-Path $portable 'THIRD_PARTY_NOTICES.txt') -Force
  Copy-Item -LiteralPath "$root\README.md" -Destination (Join-Path $portable 'README.md') -Force
  Compress-Archive -LiteralPath @((Join-Path $portable 'WindDesk.exe'),(Join-Path $portable 'LICENSE.txt'),(Join-Path $portable 'THIRD_PARTY_NOTICES.txt'),(Join-Path $portable 'README.md')) -DestinationPath (Join-Path $out "WindDesk-v$version-windows-x64.zip") -Force
  function Write-Checksums {
    Get-ChildItem -LiteralPath $out -File | Where-Object Name -match '\.(exe|zip)$' | Sort-Object Name | ForEach-Object {
      "$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
    } | Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii
  }
  Copy-Item -LiteralPath "$root\apps\desktop\src-tauri\resources\THIRD_PARTY_NOTICES.txt" -Destination (Join-Path $out 'THIRD_PARTY_NOTICES.txt') -Force
  Write-Checksums
  Write-Host "Unsigned portable candidate: $out"
  if (-not $PortableOnly) {
    Push-Location "$root\apps\desktop"
    try {
      node "$root\apps\desktop\ui\node_modules\@tauri-apps\cli\tauri.js" build --bundles nsis --no-sign
      if ($LASTEXITCODE) { throw "NSIS build failed; portable candidate remains available" }
    } finally { Pop-Location }
    $package = @(Get-ChildItem -LiteralPath "$root\target\release\bundle\nsis" -Filter '*setup.exe' -File)
    if ($package.Count -ne 1) { throw "Expected exactly one NSIS package" }
    Copy-Item -LiteralPath $package[0].FullName -Destination (Join-Path $out "WindDesk-v$version-x64-setup.exe") -Force
    Write-Checksums
  }
} finally { Pop-Location }
