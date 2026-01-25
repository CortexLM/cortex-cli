#!/bin/sh
# Quick check script for changed files only
# Usage: ./scripts/check-changed.sh [--fix]

set -e

FIX_MODE=false
if [ "$1" = "--fix" ]; then
    FIX_MODE=true
fi

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

echo "${YELLOW}=== Cortex Quick Check ===${NC}"

# Get changed files (staged + unstaged)
CHANGED_RS_FILES=$(git diff --name-only HEAD | grep '\.rs$' || true)
STAGED_RS_FILES=$(git diff --cached --name-only | grep '\.rs$' || true)
ALL_CHANGED=$(echo -e "$CHANGED_RS_FILES\n$STAGED_RS_FILES" | sort -u | grep -v '^$' || true)

if [ -z "$ALL_CHANGED" ]; then
    echo "${GREEN}No Rust files changed.${NC}"
    exit 0
fi

FILE_COUNT=$(echo "$ALL_CHANGED" | wc -l | tr -d ' ')
echo "Found ${YELLOW}$FILE_COUNT${NC} changed Rust file(s)"

# Find changed crates
CHANGED_CRATES=$(echo "$ALL_CHANGED" | sed 's|/src/.*||' | sort -u | grep -v '^\.' || true)

if [ "$FIX_MODE" = true ]; then
    echo ""
    echo "${YELLOW}[1/3] Formatting...${NC}"
    echo "$ALL_CHANGED" | xargs rustfmt --edition 2024 2>/dev/null || true
    
    echo "${YELLOW}[2/3] Running clippy --fix...${NC}"
    for crate in $CHANGED_CRATES; do
        if [ -f "$crate/Cargo.toml" ]; then
            crate_name=$(basename "$crate")
            if [ "$crate_name" != "cortex-gui" ] && [ "$crate_name" != "src-tauri" ]; then
                echo "  Fixing $crate_name..."
                cargo clippy -p "$crate_name" --fix --allow-dirty --allow-staged 2>/dev/null || true
            fi
        fi
    done
    
    echo "${YELLOW}[3/3] Verifying...${NC}"
    echo "$ALL_CHANGED" | xargs rustfmt --edition 2024 --check && echo "${GREEN}Format OK${NC}" || echo "${RED}Format issues remain${NC}"
else
    echo ""
    echo "${YELLOW}[1/3] Checking format...${NC}"
    if echo "$ALL_CHANGED" | xargs rustfmt --edition 2024 --check 2>/dev/null; then
        echo "${GREEN}Format OK${NC}"
    else
        echo "${RED}Format issues found. Run with --fix to auto-fix.${NC}"
    fi
    
    echo "${YELLOW}[2/3] Running clippy...${NC}"
    for crate in $CHANGED_CRATES; do
        if [ -f "$crate/Cargo.toml" ]; then
            crate_name=$(basename "$crate")
            if [ "$crate_name" != "cortex-gui" ] && [ "$crate_name" != "src-tauri" ]; then
                echo "  Checking $crate_name..."
                cargo clippy -p "$crate_name" --lib 2>&1 | grep -E "^(error|warning):" | head -10 || true
            fi
        fi
    done
    
    echo "${YELLOW}[3/3] Running cargo check...${NC}"
    for crate in $CHANGED_CRATES; do
        if [ -f "$crate/Cargo.toml" ]; then
            crate_name=$(basename "$crate")
            if [ "$crate_name" != "cortex-gui" ] && [ "$crate_name" != "src-tauri" ]; then
                if cargo check -p "$crate_name" 2>/dev/null; then
                    echo "  ${GREEN}$crate_name OK${NC}"
                else
                    echo "  ${RED}$crate_name FAILED${NC}"
                fi
            fi
        fi
    done
fi

echo ""
echo "${GREEN}=== Done ===${NC}"
