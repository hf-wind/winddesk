# Dot-source to select a portable Rust toolchain without modifying persistent PATH.
# Other developers can use their normally installed Rust toolchain.
$toolRoot = $env:WINDDESK_TOOL_ROOT
if (-not $toolRoot -and -not $env:RUSTUP_HOME -and -not $env:CARGO_HOME -and -not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $candidate = 'D:\tool\winddesk-dev'
    if (Test-Path -LiteralPath (Join-Path $candidate 'cargo\bin\cargo.exe')) { $toolRoot = $candidate }
}
if ($toolRoot) {
    $bin = Join-Path $toolRoot 'cargo\bin'
    if (-not (Test-Path -LiteralPath (Join-Path $bin 'cargo.exe'))) { throw 'WINDDESK_TOOL_ROOT must contain cargo\bin\cargo.exe' }
    $env:RUSTUP_HOME = Join-Path $toolRoot 'rustup'
    $env:CARGO_HOME = Join-Path $toolRoot 'cargo'
    if (($env:Path -split ';') -notcontains $bin) { $env:Path = "$bin;$env:Path" }
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install Rust MSVC with rustfmt and clippy, or set WINDDESK_TOOL_ROOT.' }
