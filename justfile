# =============================================================================
# JUSTFILE — rscope
# =============================================================================
# Quality gate recipes. Run `just check` before commit, `just pc-full` for full gate.

# Pre-commit: fast checks
check: fmt-check clippy test-unit
    @echo "✓ All quality checks passed"

# Pre-push: full gate
pc-full: check test-all deny
    @echo "✓ All pre-push checks passed"

# Aliases
pc: check
test: test-all

# ─── Individual recipes ───────────────────────────────────────────────────────

fmt:
    cargo fmt --all

fmt-check:
    @echo "→ Checking formatting..."
    cargo fmt --all -- --check

clippy:
    @echo "→ Running clippy (production)..."
    cargo clippy --workspace --lib --bins --all-features -- \
        -D warnings -D clippy::unwrap_used -D clippy::expect_used \
        -D clippy::panic -D clippy::allow_attributes \
        -W clippy::await_holding_lock -W clippy::dbg_macro \
        -W clippy::todo -W clippy::unimplemented -D unused_must_use
    @echo "→ Running clippy (tests)..."
    cargo clippy --workspace --tests -- \
        -D warnings -D clippy::allow_attributes_without_reason \
        -W clippy::await_holding_lock -W clippy::dbg_macro

test-unit:
    @echo "→ Running unit tests..."
    cargo nextest run --workspace --lib

test-all:
    @echo "→ Running all tests..."
    cargo nextest run --workspace --all-targets

deny:
    @echo "→ Running cargo deny..."
    cargo deny check

build:
    cargo build --workspace

build-release:
    cargo build --workspace --release

install: build-release
    cp target/release/rscope target/release/rscope-mcp ~/.local/bin/
    @echo "✓ Installed rscope + rscope-mcp to ~/.local/bin"

setup:
    @echo "→ Installing tools..."
    mise install
    prek install && prek install-hooks
    @echo "✓ Ready"

verify:
    @command -v cargo >/dev/null 2>&1 || { echo "✗ cargo not found"; exit 1; }
    @command -v cargo-nextest >/dev/null 2>&1 || { echo "✗ nextest not found"; exit 1; }
    @command -v prek >/dev/null 2>&1 || { echo "✗ prek not found"; exit 1; }
    @echo "✓ All tools found"
