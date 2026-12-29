# Build standalone local review artifact. Does not start sharing or publish.
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\dev-env.ps1"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
  pnpm --dir "$root\apps\desktop\ui" install --frozen-lockfile
  if ($LASTEXITCODE) { throw "UI dependency installation failed" }
  pnpm --dir "$root\apps\desktop\ui" build
  if ($LASTEXITCODE) { throw "UI build failed" }
  cargo build --locked -p winddesk-desktop --features custom-protocol
  if ($LASTEXITCODE) { throw "Tauri build failed" }
  $artifact = Join-Path $root "artifacts\review-final"
  New-Item -ItemType Directory -Path $artifact -Force | Out-Null
  $source = Join-Path $root "target\debug\winddesk-desktop.exe"
  $destination = Join-Path $artifact "WindDesk.exe"
  Copy-Item -LiteralPath $source -Destination $destination -Force
  $hash = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
  Set-Content -LiteralPath (Join-Path $artifact "SHA256SUMS.txt") -Value "$hash  WindDesk.exe" -Encoding ascii
  Write-Host "Review executable: $destination"
} finally { Pop-Location }
