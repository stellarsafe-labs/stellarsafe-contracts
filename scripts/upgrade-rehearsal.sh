#!/usr/bin/env bash
# Rehearses an upgrade before it is proposed: snapshots a live treasury,
# then upgrades the snapshot to the code in this checkout through governance
# and runs `migrate`, metered against mainnet limits. Read-only: nothing is
# sent to the network.
#
# Usage:
#   ./scripts/upgrade-rehearsal.sh C...CONTRACT_ID          # testnet
#   NETWORK=mainnet ./scripts/upgrade-rehearsal.sh C...ID
set -euo pipefail

NETWORK="${NETWORK:-testnet}"
CONTRACT="${1:?usage: upgrade-rehearsal.sh <contract id>}"
SNAPSHOT="$PWD/target/upgrade-rehearsal/snapshot.json"

stellar contract build
mkdir -p "$(dirname "$SNAPSHOT")"
# `stellar snapshot create` can leave out the contract's code, even when given
# its hash. Fetch the code separately; the rehearsal loads it by itself.
LIVE_WASM="$(dirname "$SNAPSHOT")/live.wasm"
stellar contract fetch --id "$CONTRACT" --network "$NETWORK" --out-file "$LIVE_WASM"
LIVE_HASH=$(sha256sum "$LIVE_WASM" | cut -d' ' -f1)

echo "Snapshotting $CONTRACT (wasm $LIVE_HASH) on $NETWORK..." >&2
rm -f "$SNAPSHOT"
stellar snapshot create --address "$CONTRACT" --network "$NETWORK" \
  --output json --out "$SNAPSHOT"
# The instance entry names the code it runs, so this checks both that the
# instance was captured and that it matches the code fetched above.
if ! grep -q "$LIVE_HASH" "$SNAPSHOT"; then
  echo "Snapshot does not contain the instance of $CONTRACT. stellar-cli may be older than the network's protocol." >&2
  exit 1
fi

STELLARSAFE_SNAPSHOT="$SNAPSHOT" STELLARSAFE_CONTRACT="$CONTRACT" \
  STELLARSAFE_LIVE_WASM="$LIVE_WASM" \
  cargo test -p stellarsafe-treasury --features upgrade-rehearsal \
  --test upgrade_rehearsal -- --nocapture
