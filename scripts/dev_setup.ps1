#!/usr/bin/env pwsh
# Bootstrap a developer environment for WClang on Windows.
#
# - Ensures `.env` exists and is populated from `.env.example`.
# - Runs `cargo fmt --check` (advisory only).
# - Verifies that `rustc`/`cargo` is available.
#
# Exit code is non-zero ONLY if a hard error occurs (e.g. cargo missing).
# Missing `.env` is intentionally non-fatal: the developer can still
# run every command that does not need LLM credentials.

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

function Info($msg)  { Write-Host "[dev-setup] $msg" -ForegroundColor Cyan }
function Warn($msg)  { Write-Host "[dev-setup] $msg" -ForegroundColor Yellow }
function Fail($msg)  { Write-Host "[dev-setup] $msg" -ForegroundColor Red }

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Fail "cargo not found in PATH. Install Rust from https://rustup.rs/ then re-run this script."
    exit 1
}

if (-not (Test-Path .\.env)) {
    if (Test-Path .\.env.example) {
        Info "Creating .env from .env.example (placeholders only — edit before using LLM features)."
        Copy-Item .\.env.example .\.env
    } else {
        Warn ".env.example missing; skipping .env bootstrap."
    }
} else {
    Info ".env already exists, leaving it untouched."
}

$cargoCheck = & cargo --version 2>&1
Info "cargo: $cargoCheck"

Info "Running cargo fmt --check (warnings only)..."
$fmt = & cargo fmt -- --check 2>&1
if ($LASTEXITCODE -ne 0) {
    Warn "cargo fmt found unformatted files. Run 'cargo fmt' before committing."
}

Info "Dev environment ready."
