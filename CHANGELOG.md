# Changelog

## [0.1.0] - Unreleased

### Added
- `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), and a README overview of the four StellarSafe repos.
- Releases also attach the contract interface (`stellarsafe_treasury.spec.json`). Tags with a suffix become pre-releases, and a tag must match the version in `Cargo.toml`.
- `docs/COMPATIBILITY.md` (client versions, pinning, breaking-change rules) and `docs/VERIFYING.md`.
- `spec/treasury.json`: a snapshot of the contract interface for the SDK, API and web repos. `make spec` regenerates it; CI and `make check` fail when the built Wasm differs from it.
- `treasury_initialized` event: the constructor emits the full starting state (config, members, asset policies, budgets, allowlist), so indexers can rebuild a treasury from events. To keep it within the network's event size limit, the constructor accepts at most 60 tiers in total, 20 budgets and 20 recipients; error `InitTooLarge` (114).
- `Period::CalendarQuarter`: department budgets that reset at the start of each UTC calendar quarter.
- `prune_proposals(ids)`: anyone can delete proposals closed for at least 30 days (`PROPOSAL_RETENTION`); `proposal_pruned` event; error `ProposalNotPrunable` (308).
- Optional independent execution (`SetIndependentExecutor`, view `independent_executor`): nobody can execute a proposal their own approval counts on. Errors `NoIndependentExecutor` (113) and `ExecutorApproved` (309).
- Approvals that would start a governance timelock ending at or after expiry are rejected; `get_proposal_state` reports it. Error `TimelockOutlivesProposal` (310).
- Upgrade rehearsal: `scripts/upgrade-rehearsal.sh` / `make rehearse` upgrades and migrates a snapshot of a live treasury under mainnet limits; nightly CI job against testnet.
- Storage layout versioning: `storage_version()`, permissionless `migrate()`, `storage_migrated` event, errors `MigrationRequired` (600) and `UnsupportedStorageVersion` (601). Writes are refused until stored data matches the code's layout.
- Treasury contract with roles (proposer, approver, executor, guardian) and self-governance; no admin key.
- Per-asset policies: per-payment cap and amount-based approval tiers (fail-closed).
- Department budgets per token, with UTC calendar-month or fixed-window accounting stored on-chain.
- Recipient allowlist.
- Proposal lifecycle: propose, approve, revoke, cancel and execute, with expiry and config-version approval invalidation.
- Guardian pause; governance-only unpause.
- Governance-controlled contract upgrade.
- Typed events for indexing; stable error codes.
- Governance timelock (`governance_delay`, `SetGovernanceDelay`) with `proposal_ready` event and guardian veto. Guardians cannot veto actions that target a guardian.
- Approval epochs: payment approvals reset only when their token's policy or budgets change; governance approvals reset on any governance execution.
- `ProposalState.ready_at`; errors `InvalidDelay` (112) and `TimelockActive` (307).
- Model-based property test (proptest) checked by mutation testing; nightly fuzz CI job.
- Pinned toolchain; release workflow publishing the Wasm SHA-256 and build provenance; `scripts/verify-build.sh`.
- Native and Wasm test suites; CI; testnet deploy script; threat model.

### Changed
- `make lint` builds the Wasm first, so `make check` works in a fresh clone and never lints against a stale build.
- Build with soroban-sdk 30.1.0 and stellar-cli 30.1.0 (testnet and mainnet run protocol 30). Contract interface unchanged; stellar-cli 30.0 or newer is now required to build.
- Upgrade rehearsal loads the treasury's current Wasm itself, because `stellar snapshot create` can omit it, and stops with a clear error if the snapshot lacks the contract.
- Testnet demo funds the treasury through `deposit()` as well as a mint, and covers a quarterly budget and a payment timelock. `NETWORK=local` rehearses it on a local network. It ends with payments active, and stops instead of replacing keys from an earlier run.
- `docs/UPGRADING.md`: storage versions, layout-change rules and the upgrade procedure. CONTRIBUTING: issue labels, Drips Wave workflow and PR checklist.
- Split contract internals out of `lib.rs` into `proposals`, `payments`, `governance` and `migration` modules. No behavior change.
- Threat model: documents the rogue-guardian re-pause outage and its bound.
