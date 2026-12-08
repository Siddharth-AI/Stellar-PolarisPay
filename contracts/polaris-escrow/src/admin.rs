use crate::errors::PolarisError;
use crate::events::PolarisEvents;
use crate::storage::{extend_instance_ttl, DataKey};
use soroban_sdk::{Address, Env, String};

pub fn initialize(env: &Env, admin: &Address) -> Result<(), PolarisError> {
    if env.storage().instance().has(&DataKey::Admin) {
        return Err(PolarisError::AlreadyInitialized);
    }
    admin.require_auth();

    env.storage().instance().set(&DataKey::Admin, admin);
    env.storage().instance().set(&DataKey::Paused, &false);
    env.storage().instance().set(&DataKey::EscrowCounter, &0u64);

    extend_instance_ttl(env);
    PolarisEvents::contract_initialized(env, admin);
    Ok(())
}

pub fn set_paused(env: &Env, paused: bool) -> Result<(), PolarisError> {
    let admin: Address = get_admin(env)?;
    admin.require_auth();

    env.storage().instance().set(&DataKey::Paused, &paused);
    extend_instance_ttl(env);
    PolarisEvents::pause_changed(env, &admin, paused);
    Ok(())
}

/// Rotates the contract administrator.
///
/// Escrowed funds are never controlled by the admin, so rotation cannot be
/// used to redirect balances: it only transfers the power to pause the protocol
/// and to perform future rotations.
pub fn transfer_admin(env: &Env, new_admin: &Address) -> Result<(), PolarisError> {
    let admin = get_admin(env)?;
    admin.require_auth();

    if admin == *new_admin {
        return Err(PolarisError::Unauthorized);
    }

    env.storage().instance().set(&DataKey::Admin, new_admin);
    extend_instance_ttl(env);
    PolarisEvents::admin_transferred(env, &admin, new_admin);
    Ok(())
}

/// Rejects calls made before [`initialize`] has stored an admin.
///
/// Without this guard every operation would silently proceed against an
/// uninitialized contract, which makes misconfigured deployments harder to
/// detect and leaves escrow counters outside admin oversight.
pub fn require_initialized(env: &Env) -> Result<(), PolarisError> {
    if env.storage().instance().has(&DataKey::Admin) {
        Ok(())
    } else {
        Err(PolarisError::NotInitialized)
    }
}

pub fn get_admin(env: &Env) -> Result<Address, PolarisError> {
    extend_instance_ttl(env);
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(PolarisError::NotInitialized)
}

pub fn is_paused(env: &Env) -> bool {
    extend_instance_ttl(env);
    env.storage()
        .instance()
        .get(&DataKey::Paused)
        .unwrap_or(false)
}

/// Returns the deployed contract crate version.
pub fn version(env: &Env) -> String {
    String::from_str(env, env!("CARGO_PKG_VERSION"))
}
