//! ERC20 token contract with EIP-2612 permit support for gas-free approvals.

use soroban_sdk::{contract, contractimpl, contracttype, Address, Bytes, BytesN, Env, String, Symbol, Vec};

const DOMAIN_NAME: &str = "Token";
const DOMAIN_VERSION: &str = "1";

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllowanceDataKey {
    pub from: Address,
    pub spender: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllowanceValue {
    pub amount: i128,
    pub expiration_ledger: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PermitData {
    pub owner: Address,
    pub spender: Address,
    pub value: i128,
    pub nonce: u64,
    pub deadline: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Allowance(AllowanceDataKey),
    Balance(Address),
    Nonce(Address),
    TotalSupply,
    Name,
    Symbol,
    Decimals,
    DomainSeparator,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TokenError {
    InsufficientBalance = 1,
    InsufficientAllowance = 2,
    PermitExpired = 3,
    InvalidSignature = 4,
    InvalidNonce = 5,
    NegativeAmount = 6,
}

#[contract]
pub struct TokenContract;

#[contractimpl]
impl TokenContract {
    pub fn initialize(env: Env, name: String, symbol: String, decimals: u32, admin: Address) {
        env.storage().instance().set(&DataKey::Name, &name);
        env.storage().instance().set(&DataKey::Symbol, &symbol);
        env.storage().instance().set(&DataKey::Decimals, &decimals);
        env.storage().instance().set(&DataKey::TotalSupply, &0i128);
        env.storage().instance().set(&DataKey::DomainSeparator, &Self::compute_domain_separator(&env));
        let _ = admin;
    }

    pub fn name(env: Env) -> String {
        env.storage().instance().get(&DataKey::Name).unwrap()
    }

    pub fn symbol(env: Env) -> String {
        env.storage().instance().get(&DataKey::Symbol).unwrap()
    }

    pub fn decimals(env: Env) -> u32 {
        env.storage().instance().get(&DataKey::Decimals).unwrap()
    }

    pub fn total_supply(env: Env) -> i128 {
        env.storage().instance().get(&DataKey::TotalSupply).unwrap_or(0)
    }

    pub fn balance_of(env: Env, id: Address) -> i128 {
        env.storage().persistent().get(&DataKey::Balance(id)).unwrap_or(0)
    }

    pub fn allowance(env: Env, from: Address, spender: Address) -> i128 {
        let key = DataKey::Allowance(AllowanceDataKey { from, spender });
        match env.storage().persistent().get::<_, AllowanceValue>(&key) {
            Some(v) if v.expiration_ledger >= env.ledger().sequence() => v.amount,
            _ => 0,
        }
    }

    pub fn approve(env: Env, from: Address, spender: Address, amount: i128, expiration_ledger: u32) {
        from.require_auth();
        if amount < 0 {
            panic!("negative amount");
        }
        let key = DataKey::Allowance(AllowanceDataKey { from, spender });
        env.storage().persistent().set(&key, &AllowanceValue { amount, expiration_ledger });
    }

    pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
        from.require_auth();
        Self::do_transfer(&env, &from, &to, amount);
    }

    pub fn transfer_from(env: Env, spender: Address, from: Address, to: Address, amount: i128) {
        spender.require_auth();
        let key = DataKey::Allowance(AllowanceDataKey { from: from.clone(), spender: spender.clone() });
        let mut allowance = match env.storage().persistent().get::<_, AllowanceValue>(&key) {
            Some(v) if v.expiration_ledger >= env.ledger().sequence() => v.amount,
            _ => 0,
        };
        if allowance < amount {
            panic!("insufficient allowance");
        }
        allowance -= amount;
        env.storage().persistent().set(&key, &AllowanceValue { amount: allowance, expiration_ledger: u32::MAX });
        Self::do_transfer(&env, &from, &to, amount);
    }

    pub fn mint(env: Env, to: Address, amount: i128) {
        if amount < 0 {
            panic!("negative amount");
        }
        let bal = Self::balance_of(env.clone(), to.clone());
        env.storage().persistent().set(&DataKey::Balance(to), &(bal + amount));
        let supply = Self::total_supply(env.clone());
        env.storage().instance().set(&DataKey::TotalSupply, &(supply + amount));
    }

    pub fn nonces(env: Env, owner: Address) -> u64 {
        env.storage().persistent().get(&DataKey::Nonce(owner)).unwrap_or(0)
    }

    pub fn domain_separator(env: Env) -> BytesN<32> {
        env.storage()
            .instance()
            .get(&DataKey::DomainSeparator)
            .unwrap_or_else(|| Self::compute_domain_separator(&env))
    }

    /// EIP-2612 permit: approve `spender` to spend `value` on behalf of `owner`
    /// using an off-chain signature, enabling gas-free approvals.
    pub fn permit(
        env: Env,
        owner: Address,
        spender: Address,
        value: i128,
        deadline: u64,
        signature: Bytes,
    ) {
        if value < 0 {
            panic!("negative amount");
        }
        if env.ledger().timestamp() > deadline {
            panic!("permit expired");
        }

        let nonce = Self::nonces(env.clone(), owner.clone());
        let digest = Self::permit_digest(&env, &owner, &spender, value, nonce, deadline);

        // Verify ECDSA signature over the permit digest.
        let sig: BytesN<64> = signature.try_into().expect("invalid signature length");
        env.crypto().secp256k1_verify(&digest, &sig, &owner.to_bytes());

        // Increment nonce to prevent replay attacks.
        env.storage().persistent().set(&DataKey::Nonce(owner.clone()), &(nonce + 1));

        // Set allowance.
        let key = DataKey::Allowance(AllowanceDataKey { from: owner, spender });
        env.storage().persistent().set(&key, &AllowanceValue { amount: value, expiration_ledger: u32::MAX });
    }

    fn do_transfer(env: &Env, from: &Address, to: &Address, amount: i128) {
        if amount < 0 {
            panic!("negative amount");
        }
        let from_bal = Self::balance_of(env.clone(), from.clone());
        if from_bal < amount {
            panic!("insufficient balance");
        }
        env.storage().persistent().set(&DataKey::Balance(from.clone()), &(from_bal - amount));
        let to_bal = Self::balance_of(env.clone(), to.clone());
        env.storage().persistent().set(&DataKey::Balance(to.clone()), &(to_bal + amount));
    }

    fn compute_domain_separator(env: &Env) -> BytesN<32> {
        // Domain separator binds the signature to this contract and network,
        // providing chain-fork safety.
        let mut data = Bytes::new(env);
        data.append(&Bytes::from_slice(env, DOMAIN_NAME.as_bytes()));
        data.append(&Bytes::from_slice(env, DOMAIN_VERSION.as_bytes()));
        data.append(&Bytes::from_slice(env, &env.current_contract_address().to_bytes()));
        data.append(&Bytes::from_slice(env, &env.ledger().network_id().to_bytes()));
        env.crypto().sha256(&data).into()
    }

    fn permit_digest(
        env: &Env,
        owner: &Address,
        spender: &Address,
        value: i128,
        nonce: u64,
        deadline: u64,
    ) -> BytesN<32> {
        let mut data = Bytes::new(env);
        data.append(&Bytes::from_slice(env, &Self::domain_separator(env.clone()).to_bytes()));
        data.append(&Bytes::from_slice(env, &owner.to_bytes()));
        data.append(&Bytes::from_slice(env, &spender.to_bytes()));
        data.append(&Bytes::from_slice(env, &value.to_be_bytes()));
        data.append(&Bytes::from_slice(env, &nonce.to_be_bytes()));
        data.append(&Bytes::from_slice(env, &deadline.to_be_bytes()));
        env.crypto().sha256(&data).into()
    }
}
