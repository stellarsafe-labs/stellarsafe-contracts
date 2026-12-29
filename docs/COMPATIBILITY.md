# Compatibility

The contract in this repository is the source of truth. The SDK, API and web repos follow it, never the reverse. This page says which versions work together.

## Versions

A row is marked compatible only after that version has been tested against a treasury running that exact contract release.

| Contract | SDK | API | Web |
|----------|-----|-----|-----|
| [0.1.0-rc.1](https://github.com/stellarsafe-labs/stellarsafe-contracts/releases/tag/v0.1.0-rc.1) (pre-release) | `main` at [`618343e`](https://github.com/stellarsafe-labs/stellarsafe-sdk/commit/618343eb0514d4a6844f47d8706e90028042d3be) (not on npm yet) | none yet | none yet |

**The SDK's `main` branch works with `v0.1.0-rc.1`.** It pins that release in [`contract.lock.json`](https://github.com/stellarsafe-labs/stellarsafe-sdk/blob/main/contract.lock.json), and its end-to-end tests against testnet [pass in CI](https://github.com/stellarsafe-labs/stellarsafe-sdk/actions/runs/52545918854) (2026-12-29). The SDK is not on npm yet, so build it from source.

**The API and web repos don't work with this contract yet.** Each was built against a different interface. Checked on 2026-12-28, by reading the code on each `main` branch:

| Repo | Commit | Main differences from this contract |
|------|--------|-------------------------------------|
| [stellarsafe-api](https://github.com/stellarsafe-labs/stellarsafe-api) 0.1.0 | `0514859` | Indexes other event names (`init`, `mem_add`, `proposed`, `executed`, ...). Reads departments as symbols and expects a single policy per treasury |
| [stellarsafe-web](https://github.com/stellarsafe-labs/stellarsafe-web) 0.1.0 | `847359c` | Calls `get_policy`, `get_period_spend`, `execute_payment` and `cancel_payment`, which do not exist |

Update this page in the same PR that makes a version compatible.

## How to pin a contract version

Each [release](https://github.com/stellarsafe-labs/stellarsafe-contracts/releases) has the Wasm, its interface (`stellarsafe_treasury.spec.json`) and `SHA256SUMS`. A client repo should:

1. Record the contract tag and the Wasm's SHA-256.
2. Generate its bindings and types from that release's files, not from a local build or from `main`.
3. Check in CI that its copy of the spec still matches the release it names.
4. Compare `contract_version()` with the versions it supports before it writes to a treasury. Release candidates report the version without the suffix: `0.1.0-rc.1` reports `0.1.0`. Use the Wasm hash to tell them apart.

## What counts as breaking

| Change | Breaking? |
|--------|-----------|
| Remove or rename a function, type, field, error or event | Yes |
| Change an argument, return type or field type | Yes |
| Change an error code, a role value, or the order of `Action` or `Period` variants | Yes |
| Change an event's topics, or remove a field from its data | Yes |
| Reject a call that used to succeed, or change what a call does | Yes |
| Add a function or event | No |
| Add an error code, an `Action` or `Period` variant, or a field to event data | No, but clients must handle unknown values |
| Change `STORAGE_VERSION` | Not for clients, but treasuries must call `migrate()` ([UPGRADING.md](UPGRADING.md)) |
| Edit doc comments | No |

Clients must therefore ignore event names and fields they don't know, and show unknown error codes and actions as unknown instead of failing.

## Version numbers

- **Before 1.0:** a breaking change raises the minor version (0.1.0 to 0.2.0). Everything else raises the patch version.
- **From 1.0:** normal [semantic versioning](https://semver.org/).
- Every breaking change is listed as such in [CHANGELOG.md](../CHANGELOG.md), with what clients must change.
- Error codes and enum positions are never reused, even across breaking releases.

A deployed treasury keeps its code until its members approve an `Upgrade`. Several contract versions will be live at once, so clients should support every version listed as compatible above.
