.PHONY: all build test test-wasm lint fmt check clean size spec spec-check fuzz rehearse

WASM := target/wasm32v1-none/release/stellarsafe_treasury.wasm
MAX_WASM_BYTES := 131072

all: check

## Build the optimized contract Wasm (requires stellar-cli >= 30.0).
build:
	stellar contract build

## Unit + scenario tests (native, fast).
test:
	cargo test --workspace

## Tests against the compiled Wasm, metered against mainnet limits.
test-wasm: build
	cargo test -p stellarsafe-treasury --features wasm-tests --test wasm

## Builds first: with all features on, clippy compiles tests that import the Wasm.
lint: build
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --all-features -- -D warnings

fmt:
	cargo fmt --all

## Fail if the Wasm exceeds the network's contract size limit.
size: build
	@size=$$(wc -c < $(WASM)); echo "wasm size: $$size bytes (limit $(MAX_WASM_BYTES))"; \
	  test $$size -le $(MAX_WASM_BYTES)

## Regenerate the interface snapshot after an intended interface change (needs jq).
spec: build
	./scripts/spec.sh

## Fail if the built Wasm's interface differs from spec/treasury.json.
spec-check: build
	./scripts/spec.sh --check

check: lint test test-wasm size spec-check

clean:
	cargo clean

## Rehearse upgrading a live treasury: make rehearse CONTRACT=C... [NETWORK=mainnet]
rehearse:
	./scripts/upgrade-rehearsal.sh $(CONTRACT)

## Long model-based fuzz run.
fuzz:
	PROPTEST_CASES=2000 cargo test --release -p stellarsafe-treasury contract_matches_reference_model
