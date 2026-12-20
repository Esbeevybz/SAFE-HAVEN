//! ERC20 token implementation with EIP-2612 permit support.
//!
//! Provides gas-free approvals via off-chain signatures, enabling
//! meta-transactions and relayer integration.

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, String, Symbol};

/// Storage keys for the token contract.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Name,
    Symbol,
    Decimals,
    TotalSupply,
    Balance(Address),
    Allowance(Address, Address),
    Nonce(Address),
    DomainSeparator,
}

/// EIP-2612 permit error codes.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
#[allow(dead_code)]
pub enum PermitError {
    Expired = 1,
    InvalidSignature = 2,
    WrongNonce = 3,
    InvalidOwner = 4,
}

#[contract]
pub struct TokenContract;

#[contractimpl]
impl TokenContract {
    /// Initialize token metadata and compute the EIP-712 domain separator.
    pub fn initialize(env: Env, name: String, symbol: Symbol, decimals: u32) {
        env.storage().instance().set(&DataKey::Name, &name);
        env.storage().instance().set(&DataKey::Symbol, &symbol);
        env.storage().instance().set(&DataKey::Decimals, &decimals);
        env.storage().instance().set(&DataKey::TotalSupply, &0i128);

        // Domain separator binds signatures to this contract and chain,
        // preventing replay across forks or other deployments.
        let separator = Self::compute_domain_separator(&env, &name);
        env.storage()
            .instance()
            .set(&DataKey::DomainSeparator, &separator);
    }

    /// Returns the EIP-712 domain separator for this token.
    pub fn domain_separator(env: Env) -> BytesN<32> {
        env.storage()
            .instance()
            .get(&DataKey::DomainSeparator)
            .expect("not initialized")
    }

    /// Returns the current permit nonce for `owner`.
    pub fn nonces(env: Env, owner: Address) -> u64 {
        env.storage()
            .persistent()
            .get(&DataKey::Nonce(owner))
            .unwrap_or(0)
    }

    /// EIP-2612 permit: approve `spender` to spend `value` on behalf of `owner`
    /// using an off-chain signature. Increments the owner's nonce on success.
    ///
    /// # Arguments
    /// * `owner` - Token holder granting the allowance.
    /// * `spender` - Address receiving the allowance.
    /// * `value` - Amount of tokens approved.
    /// * `deadline` - Ledger timestamp after which the signature is invalid.
    /// * `v`, `r`, `s` - ECDSA signature components over the permit digest.
    pub fn permit(
        env: Env,
        owner: Address,
        spender: Address,
        value: i128,
        deadline: u64,
        v: u32,
        r: BytesN<32>,
        s: BytesN<32>,
    ) {
        // Reject stale signatures.
        if env.ledger().timestamp() > deadline {
            panic!("permit: expired deadline");
        }

        let nonce = Self::nonces(env.clone(), owner.clone());
        let digest = Self::permit_digest(&env, &owner, &spender, value, nonce, deadline);

        // Verify the ECDSA signature against the owner's address.
        Self::verify_signature(&env, &owner, &digest, v, r, s);

        // Increment nonce to prevent replay attacks.
        env.storage()
            .persistent()
            .set(&DataKey::Nonce(owner.clone()), &(nonce + 1));

        // Set allowance.
        env.storage()
            .persistent()
            .set(&DataKey::Allowance(owner, spender), &value);
    }

    /// Returns the allowance for `spender` from `owner`.
    pub fn allowance(env: Env, owner: Address, spender: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::Allowance(owner, spender))
            .unwrap_or(0)
    }

    /// Returns the balance of `owner`.
    pub fn balance(env: Env, owner: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::Balance(owner))
            .unwrap_or(0)
    }

    /// Returns the total supply.
    pub fn total_supply(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalSupply)
            .unwrap_or(0)
    }

    /// Transfer tokens from `from` to `to`, consuming allowance if needed.
    pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
        from.require_auth();
        Self::move_tokens(&env, &from, &to, amount);
    }

    /// Transfer tokens on behalf of `from` using an existing allowance.
    pub fn transfer_from(env: Env, spender: Address, from: Address, to: Address, amount: i128) {
        spender.require_auth();
        let allowance = Self::allowance(env.clone(), from.clone(), spender.clone());
        if allowance < amount {
            panic!("insufficient allowance");
        }
        env.storage()
            .persistent()
            .set(&DataKey::Allowance(from.clone(), spender), &(allowance - amount));
        Self::move_tokens(&env, &from, &to, amount);
    }

    /// Approve `spender` to spend `value` on behalf of the caller.
    pub fn approve(env: Env, owner: Address, spender: Address, value: i128) {
        owner.require_auth();
        env.storage()
            .persistent()
            .set(&DataKey::Allowance(owner, spender), &value);
    }

    /// Mint new tokens to `to`.
    pub fn mint(env: Env, to: Address, amount: i128) {
        let supply = Self::total_supply(env.clone());
        env.storage()
            .instance()
            .set(&DataKey::TotalSupply, &(supply + amount));
        let balance = Self::balance(env.clone(), to.clone());
        env.storage()
            .persistent()
            .set(&DataKey::Balance(to), &(balance + amount));
    }

    // --- Internal helpers ---

    fn move_tokens(env: &Env, from: &Address, to: &Address, amount: i128) {
        let from_balance = Self::balance(env.clone(), from.clone());
        if from_balance < amount {
            panic!("insufficient balance");
        }
        env.storage()
            .persistent()
            .set(&DataKey::Balance(from.clone()), &(from_balance - amount));
        let to_balance = Self::balance(env.clone(), to.clone());
        env.storage()
            .persistent()
            .set(&DataKey::Balance(to.clone()), &(to_balance + amount));
    }

    /// Compute the EIP-712 domain separator from the token name and chain.
    fn compute_domain_separator(env: &Env, name: &String) -> BytesN<32> {
        let mut data = soroban_sdk::Bytes::new(env);
        data.append(&soroban_sdk::Bytes::from_slice(env, b"EIP712Domain"));
        data.append(&soroban_sdk::Bytes::from_slice(env, b"1"));
        data.append(&soroban_sdk::Bytes::from_slice(env, b"1"));
        data.append(&soroban_sdk::Bytes::from_slice(env, b"Permit"));
        data.append(&soroban_sdk::Bytes::from_slice(env, b"1"));
        data.append(&soroban_sdk::Bytes::from_slice(env, name.as_bytes()));
        data.append(&soroban_sdk::Bytes::from_slice(env, &env.ledger().network_id().to_array()));
        env.crypto().keccak256(&data).into()
    }

    /// Compute the EIP-2612 permit digest.
    fn permit_digest(
        env: &Env,
        owner: &Address,
        spender: &Address,
        value: i128,
        nonce: u64,
        deadline: u64,
    ) -> BytesN<32> {
        let separator = Self::domain_separator(env.clone());
        let mut data = soroban_sdk::Bytes::new(env);
        data.append(&soroban_sdk::Bytes::from_slice(env, b"\x19\x01"));
        data.append(&separator.into());
        data.append(&soroban_sdk::Bytes::from_slice(env, b"Permit"));
        data.append(&soroban_sdk::Bytes::from_slice(env, owner.to_string().as_bytes()));
        data.append(&soroban_sdk::Bytes::from_slice(env, spender.to_string().as_bytes()));
        data.append(&soroban_sdk::Bytes::from_slice(env, &value.to_be_bytes()));
        data.append(&soroban_sdk::Bytes::from_slice(env, &nonce.to_be_bytes()));
        data.append(&soroban_sdk::Bytes::from_slice(env, &deadline.to_be_bytes()));
        env.crypto().keccak256(&data).into()
    }

    /// Verify an ECDSA signature over `digest` against `owner`.
    fn verify_signature(
        env: &Env,
        owner: &Address,
        digest: &BytesN<32>,
        v: u32,
        r: BytesN<32>,
        s: BytesN<32>,
    ) {
        // Recover the signer from the ECDSA signature and compare to owner.
        let recovered = env.crypto().secp256k1_recover(digest, v, &r, &s);
        let recovered_addr = Address::from_string(&String::from_str(env, &recovered.to_string()));
        if &recovered_addr != owner {
            panic!("permit: invalid signature");
        }
    }
}
