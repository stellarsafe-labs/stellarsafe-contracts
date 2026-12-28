# Verifying a build

Every release is built from a pinned toolchain, so anyone can rebuild it and get the same bytes. The SHA-256 of the Wasm is also the hash Stellar stores on-chain, so one number links the source, the release and a deployed treasury.

## What a release contains

| File | Contents |
|------|----------|
| `stellarsafe_treasury.wasm` | The contract |
| `stellarsafe_treasury.spec.json` | Its interface, the same as `spec/treasury.json` at that tag |
| `SHA256SUMS` | SHA-256 of both files |
| `BUILD_INFO` | Rust version, stellar-cli version and commit |

## Check the downloaded files

```sh
gh release download <tag> --repo stellarsafe-labs/stellarsafe-contracts --dir release
(cd release && sha256sum --check SHA256SUMS)
gh attestation verify release/stellarsafe_treasury.wasm --repo stellarsafe-labs/stellarsafe-contracts
```

The attestation proves that this repository's release workflow built the file.

## Rebuild from source

Use the stellar-cli version from `BUILD_INFO`: the CLI writes its version into the Wasm, so another version gives another hash. `rust-toolchain.toml` selects the Rust version.

```sh
git checkout <tag>
./scripts/verify-build.sh <sha256 of the wasm, from SHA256SUMS>
```

It prints `MATCH`, or `MISMATCH` and exits with an error.

## Check a deployed treasury

From the same checkout:

```sh
NETWORK=testnet ./scripts/verify-build.sh C...CONTRACT_ID
```

This downloads the code the contract runs now and compares it with your build. A treasury can be upgraded through governance, so check again after every `config_updated` event with an `Upgrade` action.

A matching hash proves which code runs. It does not prove the code is safe: the contract is unaudited.
