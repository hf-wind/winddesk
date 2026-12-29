# Dot-source from a developer PowerShell session. Does not modify persistent PATH.
$toolRoot = 'D:\tool\winddesk-dev'
$env:RUSTUP_HOME = Join-Path $toolRoot 'rustup'
$env:CARGO_HOME = Join-Path $toolRoot 'cargo'
$bin = Join-Path $env:CARGO_HOME 'bin'
if (($env:Path -split ';') -notcontains $bin) { $env:Path = "$bin;$env:Path" }
