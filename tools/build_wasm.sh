#!/bin/sh
# 브라우저용 솔버 빌드 → web/solver.wasm
# 처음 한 번: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")/../solver"
RUSTFLAGS="-C target-feature=+simd128" cargo build --release -p gto-solver-wasm --target wasm32-unknown-unknown --target-dir target/wasm
cp target/wasm/wasm32-unknown-unknown/release/gto_solver_wasm.wasm ../web/solver.wasm
ls -l ../web/solver.wasm
