//! Tests against the compiled Wasm, so VM instantiation and real storage
//! costs are metered against mainnet limits. Build the contract first:
//!
//! ```sh
//! stellar contract build
//! cargo test -p stellarsafe-treasury --features wasm-tests --test wasm
//! ```
#![cfg(feature = "wasm-tests")]

use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    vec,
    xdr::{AccountId, ContractEventBody, Limits, PublicKey, ScAddress, ScVal, Uint256, WriteXdr},
    Address, Env, Map, TryFromVal, Vec,
};

#[allow(clippy::too_many_arguments)]
mod treasury {
    soroban_sdk::contractimport!(
        file = "../../target/wasm32v1-none/release/stellarsafe_treasury.wasm"
    );
}

use treasury::{Action, ApprovalTier, AssetPolicy, Budget, BudgetInit, InitConfig, Period};

const TTL: u64 = 86_400;

struct Setup {
    env: Env,
    client: treasury::Client<'static>,
    id: Address,
    usdc: Address,
    members: std::vec::Vec<Address>,
    vendor: Address,
}

fn setup(member_count: usize) -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_792_065_600);
    let usdc = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let vendor = Address::generate(&env);

    let mut members = Map::new(&env);
    let mut list = std::vec::Vec::new();
    for _ in 0..member_count {
        let m = Address::generate(&env);
        members.set(m.clone(), 0b0111); // proposer | approver | executor
        list.push(m);
    }
    let mut policies = Map::new(&env);
    policies.set(
        usdc.clone(),
        AssetPolicy {
            max_amount: 10_000,
            tiers: vec![
                &env,
                ApprovalTier {
                    min_amount: 0,
                    approvals: 1,
                },
                ApprovalTier {
                    min_amount: 500,
                    approvals: 2,
                },
            ],
        },
    );
    let init = InitConfig {
        members,
        governance_threshold: 2,
        governance_delay: 0,
        max_proposal_ttl: 30 * TTL,
        allowlist_enabled: true,
        allowlist: vec![&env, vendor.clone()],
        asset_policies: policies,
        budgets: vec![
            &env,
            BudgetInit {
                department: 1,
                token: usdc.clone(),
                budget: Budget {
                    limit: 8_000,
                    period: Period::CalendarMonth,
                },
            },
        ],
    };
    let id = env.register(treasury::WASM, (init,));
    StellarAssetClient::new(&env, &usdc).mint(&id, &20_000);
    let client = treasury::Client::new(&env, &id);
    Setup {
        env,
        client,
        id,
        usdc,
        members: list,
        vendor,
    }
}

#[test]
fn payment_flow_on_wasm() {
    let s = setup(3);
    let id = s
        .client
        .propose_payment(&s.members[0], &s.usdc, &s.vendor, &600, &1, &TTL, &None);
    s.client.approve(&s.members[0], &id);
    s.client.approve(&s.members[1], &id);
    s.client.execute(&s.members[2], &id);
    assert_eq!(TokenClient::new(&s.env, &s.usdc).balance(&s.vendor), 600);
    assert_eq!(TokenClient::new(&s.env, &s.usdc).balance(&s.id), 19_400);
}

#[test]
fn fifty_approvals_fit_mainnet_limits_on_wasm() {
    let s = setup(50);
    let id = s.client.propose(
        &s.members[0],
        &Action::SetAllowlistEnabled(false),
        &TTL,
        &None,
    );
    for m in &s.members {
        s.client.approve(m, &id);
    }
    s.client.execute(&s.members[0], &id);
    let res = s.env.cost_estimate().resources();
    std::println!("execute with 50 approvals: {res:#?}");
    assert!(
        res.instructions < 100_000_000,
        "instructions: {}",
        res.instructions
    );
}

#[test]
fn governance_can_upgrade_contract() {
    let s = setup(3);
    let hash = s.env.deployer().upload_contract_wasm(treasury::WASM);
    let id = s
        .client
        .propose(&s.members[0], &Action::Upgrade(hash), &TTL, &None);
    s.client.approve(&s.members[0], &id);
    s.client.approve(&s.members[1], &id);
    s.client.execute(&s.members[0], &id);
    // Storage survives the upgrade.
    assert_eq!(s.client.get_config().version, 1);
    assert_eq!(s.client.get_members().len(), 3);
}

#[test]
fn timelocked_governance_on_wasm() {
    let s = setup(3);
    let set_delay = s.client.propose(
        &s.members[0],
        &Action::SetGovernanceDelay(TTL),
        &(2 * TTL),
        &None,
    );
    s.client.approve(&s.members[0], &set_delay);
    s.client.approve(&s.members[1], &set_delay);
    s.client.execute(&s.members[0], &set_delay);

    let id = s
        .client
        .propose(&s.members[0], &Action::Unpause, &(2 * TTL), &None);
    s.client.approve(&s.members[0], &id);
    s.client.approve(&s.members[1], &id);
    assert_eq!(
        s.client.try_execute(&s.members[0], &id),
        Err(Ok(treasury::Error::TimelockActive))
    );
    let now = s.env.ledger().timestamp();
    s.env.ledger().set_timestamp(now + TTL);
    s.client.execute(&s.members[0], &id);
}

/// Network limit on events plus return value, per transaction (testnet and
/// mainnet).
const MAX_EVENT_BYTES: u32 = 16_384;
/// Room kept free for the deploy's return value and for a factory contract
/// that deploys the treasury and emits its own event.
const EVENT_HEADROOM: u32 = 512;

/// Account addresses are 4 bytes longer in XDR than contract addresses.
fn account(env: &Env, n: u32) -> Address {
    let mut key = [7u8; 32];
    key[..4].copy_from_slice(&n.to_be_bytes());
    let id = AccountId(PublicKey::PublicKeyTypeEd25519(Uint256(key)));
    Address::try_from_val(env, &ScAddress::Account(id)).unwrap()
}

/// 50 members, 20 assets with 60 tiers, 20 budgets and 20 recipients: the
/// largest setup the constructor accepts (`MAX_*` in `types.rs`).
#[test]
fn largest_setup_deploys_within_mainnet_limits_on_wasm() {
    let env = Env::default();
    let mut members = Map::new(&env);
    for i in 0..50 {
        members.set(account(&env, i), 0b1111);
    }
    let mut asset_policies = Map::new(&env);
    let mut budgets = Vec::new(&env);
    let mut allowlist = Vec::new(&env);
    for i in 0..20 {
        let token = account(&env, 1_000 + i);
        let mut tiers = Vec::new(&env);
        for t in 0..3u32 {
            tiers.push_back(ApprovalTier {
                min_amount: t as i128,
                approvals: t + 1,
            });
        }
        let policy = AssetPolicy {
            max_amount: i128::MAX,
            tiers,
        };
        asset_policies.set(token.clone(), policy);
        budgets.push_back(BudgetInit {
            department: i,
            token,
            budget: Budget {
                limit: i128::MAX,
                period: Period::Fixed(TTL),
            },
        });
        allowlist.push_back(account(&env, 2_000 + i));
    }
    let init = InitConfig {
        members,
        governance_threshold: 2,
        governance_delay: TTL,
        max_proposal_ttl: 30 * TTL,
        allowlist_enabled: true,
        allowlist,
        asset_policies,
        budgets,
    };

    // Panics if the deploy exceeds any mainnet limit.
    let id = env.register(treasury::WASM, (init,));
    let res = env.cost_estimate().resources();
    std::println!("largest deploy: {res:#?}");

    let all = env.events().all().filter_by_contract(&id);
    let [event] = all.events() else {
        panic!("expected one event, got {}", all.events().len());
    };
    let ContractEventBody::V0(body) = &event.body;
    assert_eq!(
        body.topics.to_vec(),
        [ScVal::Symbol("treasury_initialized".try_into().unwrap())]
    );
    let size = event.to_xdr(Limits::none()).unwrap().len() as u32;
    std::println!("treasury_initialized: {size} bytes");
    assert!(
        size + EVENT_HEADROOM <= MAX_EVENT_BYTES,
        "event is {size} bytes"
    );

    let client = treasury::Client::new(&env, &id);
    assert_eq!(client.get_members().len(), 50);
    assert_eq!(client.get_policy_assets().len(), 20);
}
