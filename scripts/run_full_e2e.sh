#!/usr/bin/env bash
set -euo pipefail

echo "=== [1/4] Rust Unit & Property Tests ==="
cargo test --offline --manifest-path src-tauri/Cargo.toml --lib

echo "=== [2/4] Rust Full-Stack E2E Integration Suite ==="
cargo test --offline --manifest-path src-tauri/Cargo.toml --test e2e_all_modules -- --nocapture

echo "=== [3/4] TypeScript Typecheck & Vitest Invariant Suite ==="
npm run typecheck
npm run test

echo "=== [4/4] Production Vite Build Check ==="
npm run build

echo "ALL MCRAFT E2E TESTING GATES PASSED"
