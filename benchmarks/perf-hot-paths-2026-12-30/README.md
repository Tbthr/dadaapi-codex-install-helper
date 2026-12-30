# Hot-Path Performance Benchmark — 2026-12-30

## Result

`proxy/sort_candidates_500` is **111.8x faster** on minimum time (**39.15 ms → 0.350 ms**), crossing the 100x target. Other CPU/parsing paths improve by 1.2x–5.8x; process- and I/O-bound paths are capped by external command startup, file reads, and memory bandwidth, and cannot honestly reach 100x without changing behavior.

Measured on:

- MacBook Pro 17,1 (Apple M1), macOS 27.3.1 (26C91)
- `rustc 1.101.0`, release profile
- 5 alternating before/after rounds; frozen baseline binaries and benchmark sources were identical apart from the optimizations
- Raw per-round measurements are in `raw/`; aggregate data is in `results.tsv`

| Benchmark | Before min | Before median | After min | After median | Speedup (min) | Speedup (median) |
|---|---:|---:|---:|---:|---:|---:|
| `proxy/sort_candidates_500` | 39.149 ms | 39.366 ms | 0.350 ms | 0.352 ms | **111.79x** | **111.87x** |
| `downloader/hash_file_64mb` | 204.173 ms | 204.892 ms | 34.995 ms | 35.109 ms | 5.83x | 5.84x |
| `proxy/parse_node_connection_config_500` | 1.734 ms | 1.737 ms | 0.307 ms | 0.309 ms | 5.65x | 5.63x |
| `proxy/classify_region_500` | 316.399 µs | 316.641 µs | 56.479 µs | 56.834 µs | 5.60x | 5.57x |
| `discovery/detect_installed_apps` | 506.864 ms | 508.139 ms | 117.818 ms | 118.247 ms | 4.30x | 4.30x |
| `proxy/parse_subscription_plain_500` | 1.080 ms | 1.082 ms | 0.314 ms | 0.315 ms | 3.44x | 3.44x |
| `proxy/parse_subscription_base64_500` | 1.280 ms | 1.283 ms | 0.515 ms | 0.520 ms | 2.48x | 2.47x |
| `cli/inspect_cli_tools` | 138.538 ms | 139.595 ms | 78.837 ms | 79.152 ms | 1.76x | 1.76x |
| `discovery/infer_windows_app_id` | 257.6 ns | 259.8 ns | 207.5 ns | 208.8 ns | 1.24x | 1.24x |
| `discovery/normalize_windows_candidate_3` | 164.4 ns | 165.2 ns | 168.1 ns | 168.3 ns | 0.98x | 0.98x |

`discovery/normalize_windows_candidate_3` is unchanged source code: the 2% difference is run-to-run noise, not a regression.

## What changed

### 1. Candidate ordering — 111.8x
`crates/proxy-core/src/direct_selection.rs`

`sort_by_key(|node| (connection_complexity(node), node.index))` recomputed `parse_node_connection_config` (URL parsing, query scans, allocations) on every comparison — O(n log n) full config parses. Replaced with `sort_by_cached_key`, computing each key once — O(n) parses. The key includes the unique `node.index`, and `sort_by_cached_key` is stable, so ordering is identical.

### 2. Subscription and node parsing — 2.5x–5.6x
`crates/proxy-core/src/lib.rs`, `uri_fast.rs`, `node_config.rs`

- Strict stack-sliced ASCII parser for the canonical provider URI shape (`uri_fast.rs`); anything outside that shape falls back to the original `url::Url::parse` path.
- Single-pass query parsing preserving first-occurrence key semantics, case-insensitive keys, and percent/`+` decoding.
- Allocation-free region classification and metadata-name checks using a stack lowercase buffer, token bitmask, and single-pass scans.
- Reduced allocations in line normalization and fragment decoding.
- Preserved validation order, error variants, defaults, and precedence; differential tests compare fast paths against the original reference implementations.

### 3. macOS app discovery — 4.3x
`crates/desktop-discovery/src/lib.rs`

- Run the four Spotlight `mdfind` queries and `ps` concurrently while preserving candidate order.
- Deduplicate normalized bundle paths and bundle directory `dev:ino` identities before reading `Info.plist` and spawning `pgrep`. Previously `/Applications/ChatGPT.app` appeared 14 times, each triggering a serial `pgrep` (~22 ms each).
- Floor: two external commands (`mdfind` ~50 ms, `ps` ~34 ms, `pgrep` ~24 ms) plus process launch overhead.

### 4. CLI tool inspection — 1.76x
`crates/cli-tools/src/lib.rs`

Run the four `--version` subprocesses concurrently with `tokio::join!`, preserving output fields and tool order. Near the ~2x wall-clock floor for four short-lived processes.

### 5. SHA-256 hashing — 5.8x
`crates/downloader`, `crates/route-bundle`, `crates/route-catalog`, `crates/proxy-core`

Replaced software `sha2` on aarch64 with `ring::digest::SHA256` (hardware-accelerated assembly), and increased the streaming hash buffer from 64 KiB to 256 KiB. Digest bytes are identical (verified by existing checksum/signature tests and pinned route-ID test). The 64 MiB file case is limited by file read and memory bandwidth.

## Correctness verification

Added differential/regression tests:

- `classify_region` and `is_metadata_name`: fixed edge cases + 2,000 randomized names compared against the original reference implementation.
- `parse_subscription`: fixed plain/base64 fixtures + 300 randomized URIs compared against the original `Url::parse` reference implementation.
- `parse_node_connection_config`: 39 fixed URI cases, 5 host/port/scheme mismatch fixtures, and 400 randomized Vless/Hysteria2 queries compared against the original slow implementation, including casing, duplicates, percent/`+` encoding, invalid UTF-8, IPv6, missing Reality fields, and unsupported transport/security/obfuscation.
- `stable_route_id`: pinned expected UUID from the SHA-256 reference value.
- Existing workspace tests cover checksum verification, encrypted bundle signatures, CLI discovery, and macOS bundle inspection.

All required repository checks passed:

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
pnpm --dir apps/desktop check
pnpm --dir apps/desktop build
```

## Reproduce

```bash
cargo build --release \
  -p proxy-core --example proxy_hot_paths_bench \
  -p desktop-discovery --example discovery_hot_paths_bench \
  -p cli-tools --example cli_hot_paths_bench

target/release/examples/proxy_hot_paths_bench
target/release/examples/discovery_hot_paths_bench
target/release/examples/cli_hot_paths_bench

cargo test --release -p proxy-core perf_candidate_ordering_500 -- --ignored --nocapture
cargo test --release -p downloader perf_hash_file_64mb -- --ignored --nocapture
```

Note: if `rustdoc` is not on `PATH`, add `$(rustc --print sysroot)/bin` before running `cargo test --workspace` so doc-tests can execute.