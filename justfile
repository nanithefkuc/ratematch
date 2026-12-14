# Standalone `ratematch` tooling. Run `just --list` for the public surface.

set shell := ["bash", "-uc"]
set positional-arguments

_default:
    @just --list --unsorted

# Verify required tools and toolchains are installed on this node.
doctor:
    @command -v cargo >/dev/null || (echo "missing cargo" >&2; exit 1)
    @command -v rustc >/dev/null || (echo "missing rustc" >&2; exit 1)
    @rustc --version
    @cargo --version
    @cargo fmt --version >/dev/null 2>&1 || echo "note: rustfmt not installed"
    @cargo clippy --version >/dev/null 2>&1 || echo "note: clippy not installed"
    @command -v cargo-nextest >/dev/null 2>&1 || echo "note: cargo-nextest not installed (falling back to cargo test)"
    @command -v cargo-llvm-cov >/dev/null 2>&1 || echo "note: cargo-llvm-cov not installed"
    @command -v cargo-public-api >/dev/null 2>&1 || echo "note: cargo-public-api not installed (needed for 'just validate api')"

# Run the crate test suite (uses cargo-nextest when installed, plus doctests).
test *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    if command -v cargo-nextest >/dev/null 2>&1; then
        cargo nextest run "$@"
        cargo test --doc
    else
        cargo test "$@"
    fi

# Run the PR validation gate (`all`), or one check (lint, doc, features, examples, coverage, cross, api, package, publish-dry).
validate CHECK="all":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{CHECK}}" in
        all)
            just validate lint
            just validate doc
            just validate features
            just validate examples
            just validate coverage
            echo "ratematch: validated"
            ;;
        lint)
            cargo fmt --all --check
            cargo clippy --all-targets -- -D warnings
            ;;
        doc)
            RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
            ;;
        features)
            if command -v cargo-nextest >/dev/null 2>&1; then
                cargo nextest run --locked
                cargo test --doc --locked
            else
                cargo test --locked
                cargo test --doc --locked
            fi
            ;;
        examples)
            cargo run --locked --example consumer_fit
            ;;
        coverage)
            cargo llvm-cov clean --workspace
            if command -v cargo-nextest >/dev/null 2>&1; then
                CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo llvm-cov nextest --locked --no-report
            else
                CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo llvm-cov test --locked --no-report
            fi
            cargo llvm-cov report --summary-only --fail-under-lines 95
            ;;
        cross)
            cargo build --locked --lib --target aarch64-unknown-linux-gnu --no-default-features
            cargo build --locked --lib --target wasm32-wasip1 --no-default-features
            ;;
        api)
            if [[ ! -f api/surface.txt ]]; then
                echo "api: missing api/surface.txt (run 'just api-update' to generate committed surface)" >&2
                exit 1
            fi
            command -v cargo-public-api >/dev/null 2>&1 || {
                echo "api: missing cargo-public-api (install cargo-public-api@0.52.0)" >&2
                exit 2
            }
            tmp=$(mktemp)
            trap 'rm -f "$tmp"' EXIT
            cargo +nightly-2026-09-30 public-api -s --color never > "$tmp"
            if ! diff -u api/surface.txt "$tmp"; then
                echo "api: public surface differs from committed api/surface.txt; authorized changes run 'just api-update'" >&2
                exit 1
            fi
            echo "api: public surface matches api/surface.txt"
            ;;
        package)
            cargo package --locked
            ;;
        publish-dry)
            cargo publish --locked --dry-run
            ;;
        *)
            printf 'validate: unknown check "%s"\n' "{{CHECK}}" >&2
            printf 'valid checks: all lint doc features examples coverage cross api package publish-dry\n' >&2
            exit 2
            ;;
    esac

# Regenerate committed api/surface.txt (run only inside an authorized API change).
api-update:
    #!/usr/bin/env bash
    set -euo pipefail
    command -v cargo-public-api >/dev/null 2>&1 || {
        echo "api-update: missing cargo-public-api (install cargo-public-api@0.52.0)" >&2
        exit 2
    }
    mkdir -p api
    tmp=$(mktemp)
    trap 'rm -f "$tmp"' EXIT
    cargo +nightly-2026-09-30 public-api -s --color never > "$tmp"
    cp "$tmp" api/surface.txt
    echo "api: updated api/surface.txt; review git diff -- api/surface.txt"

# Run criterion benchmarks (run under the target host benchmark lock and core pin).
bench *ARGS:
    cargo bench {{ARGS}}

# Run the standalone permissive competitor comparison suite (run under lock + core pin).
bench-compare *ARGS:
    cargo bench --manifest-path benches/compare/Cargo.toml {{ARGS}}
