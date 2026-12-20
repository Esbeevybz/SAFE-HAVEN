#![no_std]

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, BytesN, Env, Symbol, Vec};

/// Default time-lock delay for upgrades: 7 days (in seconds).
pub const UPGRADE_DELAY: u64 = 7 * 24 * 60 * 60;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum UpgradeError {
    NotAuthorized = 1,
    UpgradeNotQueued = 2,
    TimeLockNotElapsed = 3,
    UpgradeAlreadyQueued = 4,
    NoPendingUpgrade = 5,
    Paused = 6,
    InvalidDelay = 7,
    AlreadyInitialized = 8,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingUpgrade {
    pub implementation: BytesN<32>,
    pub queued_at: u64,
    pub activates_at: u64,
    pub proposer: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Admin,
    Implementation,
    PendingUpgrade,
    Paused,
    Delay,
}

#[contract]
pub struct UpgradeableProxy;

#[contractimpl]
impl UpgradeableProxy {
    /// Initialize the proxy with an admin (multi-sig) and initial implementation.
    pub fn initialize(env: Env, admin: Address, implementation: BytesN<32>) -> Result<(), UpgradeError> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(UpgradeError::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Implementation, &implementation);
        env.storage().instance().set(&DataKey::Delay, &UPGRADE_DELAY);
        env.storage().instance().set(&DataKey::Paused, &false);
        env.events().publish((Symbol::new(&env, "initialized"),), (admin, implementation));
        Ok(())
    }

    /// Propose an upgrade. Starts the time-lock; users may exit before activation.
    pub fn propose_upgrade(env: Env, new_implementation: BytesN<32>) -> Result<(), UpgradeError> {
        let admin = Self::admin(&env)?;
        admin.require_auth();
        if Self::is_paused(&env) {
            return Err(UpgradeError::Paused);
        }
        if env.storage().instance().has(&DataKey::PendingUpgrade) {
            return Err(UpgradeError::UpgradeAlreadyQueued);
        }
        let delay: u64 = env.storage().instance().get(&DataKey::Delay).unwrap_or(UPGRADE_DELAY);
        let now = env.ledger().timestamp();
        let pending = PendingUpgrade {
            implementation: new_implementation.clone(),
            queued_at: now,
            activates_at: now + delay,
            proposer: admin.clone(),
        };
        env.storage().instance().set(&DataKey::PendingUpgrade, &pending);
        env.events().publish(
            (Symbol::new(&env, "upgrade_proposed"),),
            (new_implementation, now, now + delay, admin),
        );
        Ok(())
    }

    /// Cancel a queued upgrade before activation.
    pub fn cancel_upgrade(env: Env) -> Result<(), UpgradeError> {
        let admin = Self::admin(&env)?;
        admin.require_auth();
        if !env.storage().instance().has(&DataKey::PendingUpgrade) {
            return Err(UpgradeError::NoPendingUpgrade);
        }
        env.storage().instance().remove(&DataKey::PendingUpgrade);
        env.events().publish((Symbol::new(&env, "upgrade_cancelled"),), admin);
        Ok(())
    }

    /// Execute a queued upgrade once the time-lock has elapsed.
    pub fn execute_upgrade(env: Env) -> Result<(), UpgradeError> {
        let admin = Self::admin(&env)?;
        admin.require_auth();
        if Self::is_paused(&env) {
            return Err(UpgradeError::Paused);
        }
        let pending: PendingUpgrade = env
            .storage()
            .instance()
            .get(&DataKey::PendingUpgrade)
            .ok_or(UpgradeError::UpgradeNotQueued)?;
        let now = env.ledger().timestamp();
        if now < pending.activates_at {
            return Err(UpgradeError::TimeLockNotElapsed);
        }
        let previous: BytesN<32> = env
            .storage()
            .instance()
            .get(&DataKey::Implementation)
            .ok_or(UpgradeError::UpgradeNotQueued)?;
        env.storage().instance().set(&DataKey::Implementation, &pending.implementation);
        env.storage().instance().remove(&DataKey::PendingUpgrade);
        env.events().publish(
            (Symbol::new(&env, "upgrade_executed"),),
            (previous, pending.implementation, now),
        );
        Ok(())
    }

    /// Emergency pause prevents upgrade execution.
    pub fn set_paused(env: Env, paused: bool) -> Result<(), UpgradeError> {
        let admin = Self::admin(&env)?;
        admin.require_auth();
        env.storage().instance().set(&DataKey::Paused, &paused);
        env.events().publish((Symbol::new(&env, "paused"),), paused);
        Ok(())
    }

    /// Update the time-lock delay (admin only).
    pub fn set_delay(env: Env, delay: u64) -> Result<(), UpgradeError> {
        let admin = Self::admin(&env)?;
        admin.require_auth();
        if delay == 0 {
            return Err(UpgradeError::InvalidDelay);
        }
        env.storage().instance().set(&DataKey::Delay, &delay);
        env.events().publish((Symbol::new(&env, "delay_updated"),), delay);
        Ok(())
    }

    /// Transfer admin (multi-sig) authority.
    pub fn transfer_admin(env: Env, new_admin: Address) -> Result<(), UpgradeError> {
        let admin = Self::admin(&env)?;
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &new_admin);
        env.events().publish((Symbol::new(&env, "admin_transferred"),), (admin, new_admin));
        Ok(())
    }

    /// View current implementation address.
    pub fn implementation(env: Env) -> BytesN<32> {
        env.storage().instance().get(&DataKey::Implementation).unwrap()
    }

    /// View pending upgrade, if any.
    pub fn pending_upgrade(env: Env) -> Option<PendingUpgrade> {
        env.storage().instance().get(&DataKey::PendingUpgrade)
    }

    /// View pause state.
    pub fn is_paused(env: Env) -> bool {
        env.storage().instance().get(&DataKey::Paused).unwrap_or(false)
    }

    /// View configured delay.
    pub fn delay(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::Delay).unwrap_or(UPGRADE_DELAY)
    }

    /// View admin.
    pub fn admin(env: &Env) -> Result<Address, UpgradeError> {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(UpgradeError::NotAuthorized)
    }

    /// Forward a call to the current implementation (transparent proxy behavior).
    /// Users can invoke this to interact with the active implementation.
    pub fn forward(env: Env, function: Symbol, args: Vec<soroban_sdk::Val>) -> soroban_sdk::Val {
        let implementation: BytesN<32> = env
            .storage()
            .instance()
            .get(&DataKey::Implementation)
            .unwrap();
        let impl_addr = Address::from_contract_id(&env, &implementation);
        env.invoke_contract::<soroban_sdk::Val>(&impl_addr, &function, args)
    }
}
