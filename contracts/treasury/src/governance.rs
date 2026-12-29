//! Governance actions: validation, application and the invariants that keep
//! the treasury from locking itself out.

use soroban_sdk::{Address, ContractExecutable, Env, Map, Vec};

use crate::errors::Error;
use crate::payments::validate_payment;
use crate::policy::{max_tier_approvals, validate_asset_policy, validate_budget};
use crate::storage as st;
use crate::types::{
    Action, AssetPolicy, Config, InitConfig, PaymentTimelock, ALL_ROLES, MAX_ASSETS,
    MAX_GOVERNANCE_DELAY, MAX_INIT_ALLOWLIST, MAX_INIT_BUDGETS, MAX_INIT_TIERS, MAX_MEMBERS,
    MAX_PAYMENT_DELAY, MAX_PROPOSAL_TTL_CAP, MIN_PROPOSAL_TTL_CAP, ROLE_APPROVER, ROLE_EXECUTOR,
    ROLE_PROPOSER,
};

fn validate_roles(roles: u32) -> Result<(), Error> {
    if roles == 0 || roles & !ALL_ROLES != 0 {
        return Err(Error::InvalidRoles);
    }
    Ok(())
}

pub fn validate_member(env: &Env, member: &Address, roles: u32) -> Result<(), Error> {
    if *member == env.current_contract_address() {
        return Err(Error::InvalidMember);
    }
    validate_roles(roles)
}

pub fn validate_ttl_cap(ttl: u64) -> Result<(), Error> {
    if !(MIN_PROPOSAL_TTL_CAP..=MAX_PROPOSAL_TTL_CAP).contains(&ttl) {
        return Err(Error::InvalidTtl);
    }
    Ok(())
}

/// Keeps the starting state small enough for the `treasury_initialized` event.
/// Member and asset counts are limited by `check_invariants`.
pub fn validate_init_size(init: &InitConfig) -> Result<(), Error> {
    let tiers = init
        .asset_policies
        .values()
        .iter()
        .fold(0u32, |sum, p| sum.saturating_add(p.tiers.len()));
    if tiers > MAX_INIT_TIERS
        || init.budgets.len() > MAX_INIT_BUDGETS
        || init.allowlist.len() > MAX_INIT_ALLOWLIST
    {
        return Err(Error::InitTooLarge);
    }
    Ok(())
}

/// A payment timelock must delay some positive amount by a non-zero time of
/// at most `MAX_PAYMENT_DELAY`. That it is shorter than `max_proposal_ttl`
/// is checked by `check_invariants`.
pub fn validate_payment_timelock(timelock: &PaymentTimelock) -> Result<(), Error> {
    if timelock.delay_from <= 0 {
        return Err(Error::InvalidPolicy);
    }
    if timelock.delay == 0 || timelock.delay > MAX_PAYMENT_DELAY {
        return Err(Error::InvalidDelay);
    }
    Ok(())
}

pub fn put_asset_policy(
    env: &Env,
    assets: &mut Vec<Address>,
    token: &Address,
    policy: &AssetPolicy,
) -> Result<(), Error> {
    validate_asset_policy(policy)?;
    if !assets.contains(token) {
        if assets.len() >= MAX_ASSETS {
            return Err(Error::TooManyAssets);
        }
        assets.push_back(token.clone());
    }
    st::set_asset_policy(env, token, policy);
    Ok(())
}

/// Static checks at proposal time so obviously invalid proposals fail fast.
/// Everything is checked again, against the then-current state, on execute.
pub fn prevalidate(env: &Env, config: &Config, action: &Action) -> Result<(), Error> {
    match action {
        Action::Payment(payment) => validate_payment(env, config, payment).map(|_| ()),
        Action::AddMember(member, roles) | Action::UpdateMember(member, roles) => {
            validate_member(env, member, *roles)
        }
        Action::SetGovernanceThreshold(0) => Err(Error::InvalidThreshold),
        Action::SetMaxProposalTtl(ttl) => validate_ttl_cap(*ttl),
        Action::SetGovernanceDelay(delay) if *delay > MAX_GOVERNANCE_DELAY => {
            Err(Error::InvalidDelay)
        }
        Action::SetAssetPolicy(_, policy) => validate_asset_policy(policy),
        Action::SetBudget(_, _, budget) => validate_budget(budget),
        Action::SetPaymentTimelock(_, timelock) => validate_payment_timelock(timelock),
        _ => Ok(()),
    }
}

pub fn apply_governance(
    env: &Env,
    action: &Action,
    config: &mut Config,
    members: &mut Map<Address, u32>,
    assets: &mut Vec<Address>,
) -> Result<(), Error> {
    match action {
        Action::Payment(_) => unreachable!("payments are not governance actions"),
        Action::AddMember(member, roles) => {
            validate_member(env, member, *roles)?;
            if members.contains_key(member.clone()) {
                return Err(Error::MemberExists);
            }
            members.set(member.clone(), *roles);
        }
        Action::UpdateMember(member, roles) => {
            validate_member(env, member, *roles)?;
            if !members.contains_key(member.clone()) {
                return Err(Error::MemberNotFound);
            }
            members.set(member.clone(), *roles);
        }
        Action::RemoveMember(member) => {
            if members.remove(member.clone()).is_none() {
                return Err(Error::MemberNotFound);
            }
        }
        Action::SetGovernanceThreshold(threshold) => config.governance_threshold = *threshold,
        Action::SetMaxProposalTtl(ttl) => {
            validate_ttl_cap(*ttl)?;
            config.max_proposal_ttl = *ttl;
        }
        // Changes to a token's rules invalidate approvals on pending
        // payments in that token (and only that token).
        Action::SetAssetPolicy(token, policy) => {
            put_asset_policy(env, assets, token, policy)?;
            st::bump_asset_epoch(env, token);
        }
        Action::RemoveAssetPolicy(token) => {
            let index = assets.first_index_of(token).ok_or(Error::NotConfigured)?;
            assets.remove(index);
            st::remove_asset_policy(env, token);
            st::bump_asset_epoch(env, token);
        }
        Action::SetBudget(department, token, budget) => {
            validate_budget(budget)?;
            st::set_budget(env, *department, token, budget);
            st::bump_asset_epoch(env, token);
        }
        Action::RemoveBudget(department, token) => {
            if st::get_budget(env, *department, token).is_none() {
                return Err(Error::NotConfigured);
            }
            st::remove_budget(env, *department, token);
            st::bump_asset_epoch(env, token);
        }
        Action::SetAllowlistEnabled(enabled) => config.allowlist_enabled = *enabled,
        Action::SetRecipientAllowed(recipient, allowed) => {
            st::set_allowed(env, recipient, *allowed)
        }
        Action::Unpause => config.paused = false,
        // The new code takes over after this invocation. If it uses a newer
        // storage layout, writes are refused until `migrate` runs.
        Action::Upgrade(wasm_hash) => env
            .deployer()
            .update_current_contract(ContractExecutable::Wasm(wasm_hash.clone())),
        Action::SetGovernanceDelay(delay) => config.governance_delay = *delay,
        Action::SetIndependentExecutor(on) => st::set_independent_executor(env, *on),
        // Like any change to a token's rules, this resets approvals (and
        // with them any running timelock) on pending payments in the token.
        Action::SetPaymentTimelock(token, timelock) => {
            validate_payment_timelock(timelock)?;
            st::set_payment_timelock(env, token, timelock);
            st::bump_asset_epoch(env, token);
        }
        Action::RemovePaymentTimelock(token) => {
            if st::get_payment_timelock(env, token).is_none() {
                return Err(Error::NotConfigured);
            }
            st::remove_payment_timelock(env, token);
            st::bump_asset_epoch(env, token);
        }
    }
    Ok(())
}

/// Invariants that must hold after initialization and after every
/// governance action, so the treasury can never lock itself out.
pub fn check_invariants(
    env: &Env,
    config: &Config,
    members: &Map<Address, u32>,
    assets: &Vec<Address>,
) -> Result<(), Error> {
    let n = members.len();
    if n == 0 || n > MAX_MEMBERS {
        return Err(Error::InvalidMemberCount);
    }
    let (mut proposers, mut approvers, mut executors) = (0u32, 0u32, 0u32);
    let mut executor_only = false;
    for (_, roles) in members.iter() {
        proposers += (roles & ROLE_PROPOSER != 0) as u32;
        approvers += (roles & ROLE_APPROVER != 0) as u32;
        executors += (roles & ROLE_EXECUTOR != 0) as u32;
        executor_only |= roles & ROLE_EXECUTOR != 0 && roles & ROLE_APPROVER == 0;
    }
    if proposers == 0 || approvers == 0 || executors == 0 {
        return Err(Error::MissingRequiredRole);
    }
    if config.governance_threshold == 0 || config.governance_threshold > approvers {
        return Err(Error::InvalidThreshold);
    }
    if config.governance_delay > MAX_GOVERNANCE_DELAY
        || config.governance_delay >= config.max_proposal_ttl
    {
        return Err(Error::InvalidDelay);
    }
    if assets.len() > MAX_ASSETS {
        return Err(Error::TooManyAssets);
    }
    let mut most_approvals = config.governance_threshold;
    for token in assets.iter() {
        let policy = st::get_asset_policy(env, &token).ok_or(Error::InvalidPolicy)?;
        let tier_max = max_tier_approvals(&policy);
        if tier_max > approvers {
            return Err(Error::InvalidThreshold);
        }
        most_approvals = most_approvals.max(tier_max);
        // A timelocked payment must be able to run before it expires.
        if let Some(timelock) = st::get_payment_timelock(env, &token) {
            if timelock.delay >= config.max_proposal_ttl {
                return Err(Error::InvalidDelay);
            }
        }
    }
    // With independent execution, some executor must be able to run every
    // proposal without being one of the approvers it needs.
    if st::get_independent_executor(env) {
        let available = if executor_only {
            approvers
        } else {
            approvers - 1
        };
        if most_approvals > available {
            return Err(Error::NoIndependentExecutor);
        }
    }
    Ok(())
}
