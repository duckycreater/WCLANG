#!/bin/bash
# =============================================================================
# WClang Julia Scientific Layer - Quick Setup
# =============================================================================

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_FILE="$SCRIPT_DIR/Project.toml"

echo "=== WClang Julia Scientific Layer Setup ==="

# Check Julia installation
if ! command -v julia &> /dev/null; then
    echo "ERROR: Julia not found. Please install Julia 1.10+."
    exit 1
fi

# Get Julia version
JULIA_VERSION=$(julia --version | grep -oP '\d+\.\d+')
echo "Found Julia $JULIA_VERSION"

# Install packages
echo "Installing Julia packages..."
julia --project="$SCRIPT_DIR" -e '
    using Pkg
    Pkg.instantiate()
    Pkg.precompile()
'

# Run tests
echo "Running tests..."
julia --project="$SCRIPT_DIR" -e '
    using Pkg
    Pkg.test()
'

echo "=== Setup Complete ==="
