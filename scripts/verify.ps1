# Local verification, no publishing and no state mutations.
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\dev-env.ps1"
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
  function Assert-Exit([string]$step) {
    if ($LASTEXITCODE -ne 0) { throw "$step failed (exit $LASTEXITCODE)" }
  }
  rustc --version; Assert-Exit "rustc"
  cargo --version; Assert-Exit "cargo"
  cargo fmt --all --check; Assert-Exit "format"
  cargo clippy --workspace --all-targets --locked -- -D warnings; Assert-Exit "clippy"
  cargo test --workspace --locked; Assert-Exit "Rust tests"
  cargo run --locked -p winddesk-source-windows; Assert-Exit "native media probe"
  node --test scripts/probe-capabilities.test.mjs; Assert-Exit "read-only capability tests"
} finally { Pop-Location }
