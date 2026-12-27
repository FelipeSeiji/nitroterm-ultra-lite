#!/bin/sh
set -eu
cd "$(dirname "$0")"
rustc --edition 2021 -C panic=abort -C opt-level=z -C llvm-args=-min-jump-table-entries=256 -C lto -C relocation-model=static -C link-arg=-nostdlib -C link-arg=-Wl,--strip-all -C link-arg=-Wl,-T,layout.ld,--build-id=none src/main.rs -o nitroterm
