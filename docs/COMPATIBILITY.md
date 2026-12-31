# Compatibility

The contract in this repository is the source of truth. The SDK, API and web repos follow it, never the reverse. This page says which versions work together.

## Versions

A row is marked compatible only after that version has been tested against a treasury running that exact contract release.

| Contract | SDK | API | Web |
|----------|-----|-----|-----|
| [0.1.0-rc.1](https://github.com/stellarsafe-labs/stellarsafe-contracts/releases/tag/v0.1.0-rc.1) (pre-release) | [0.2.0](https://www.npmjs.com/package/@stellarsafe/sdk/v/0.2.0) | [main at b989dc9 (no release yet)](https://github.com/stellarsafe-labs/stellarsafe-api/commit/b989dc9b3aa13a46631cefbb1071b189e99d2709) | [main at 4cb22f3 (no release yet)](https://github.com/stellarsafe-labs/stellarsafe-web/commit/4cb22f3d5b85900a6f43ae6eefb728931a4bd50a) |

**SDK 0.2.0 works with `v0.1.0-rc.1`** and is on npm: `npm install @stellarsafe/sdk`. It pins that contract release in [`contract.lock.json`](https://github.com/stellarsafe-labs/stellarsafe-sdk/blob/v0.2.0/contract.lock.json), and its end-to-end tests against testnet [pass in CI](https://github.com/stellarsafe-labs/stellarsafe-sdk/actions/runs/52554923354) on the released commit (2026-12-29). SDK 0.1.0 was never published and used a different interface.

**The API's `main` branch works with `v0.1.0-rc.1`**, but has no release yet. It pins that contract release in its [`contract.lock.json`](https://github.com/stellarsafe-labs/stellarsafe-api/blob/b989dc9b3aa13a46631cefbb1071b189e99d2709/contract.lock.json) and uses SDK 0.2.0. Its end-to-end tests compare what the API returns with the contract's own views on the shared testnet treasury, and [pass in CI](https://github.com/stellarsafe-labs/stellarsafe-api/actions/runs/52740717567) at commit `b989dc9` (2026-12-30). Not covered yet: approval counts, timelock end times and the blocking reason for open proposals, because that treasury has none.

**The web's `main` branch works with `v0.1.0-rc.1`**, but has no release yet. It names that contract release and its Wasm hash in [`release.ts`](https://github.com/stellarsafe-labs/stellarsafe-web/blob/4cb22f3d5b85900a6f43ae6eefb728931a4bd50a/src/lib/contract/release.ts) and uses SDK 0.2.0. Its read-only tests open the shared testnet treasury with the real app, and [pass in CI](https://github.com/stellarsafe-labs/stellarsafe-web/actions/runs/52970378713) at commit `4cb22f3` (2026-12-31). The [Testnet workflow](https://github.com/stellarsafe-labs/stellarsafe-web/actions/workflows/testnet.yml) is scheduled to repeat them every day. Not covered yet: a transaction signed with a real wallet (writes have only been simulated), and the web app against a running API.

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
