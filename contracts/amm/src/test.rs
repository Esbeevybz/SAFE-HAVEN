#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Env};

use crate::{AmmContract, AmmContractClient, PoolConfig, SwapError};

fn setup(env: &Env) -> (AmmContractClient<'_>, Address, Address, Address) {
    let contract_id = env.register_contract(None, AmmContract);
    let client = AmmContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    let token_a = Address::generate(env);
    let token_b = Address::generate(env);
    client.initialize(&admin, &token_a, &token_b, &30u32, &10u32);
    (client, admin, token_a, token_b)
}

#[test]
fn test_constant_product_formula() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _a, _b) = setup(&env);

    let lp = Address::generate(&env);
    client.add_liquidity(&lp, &1_000_000i128, &1_000_000i128);

    let (reserve_a, reserve_b) = client.get_reserves();
    assert_eq!(reserve_a, 1_000_000);
    assert_eq!(reserve_b, 1_000_000);

    let amount_in = 10_000i128;
    let out = client.get_amount_out(&amount_in, &reserve_a, &reserve_b);
    // x*y=k invariant: (reserve_a + amount_in) * (reserve_b - out) >= k
    let k_before = reserve_a * reserve_b;
    let k_after = (reserve_a + amount_in) * (reserve_b - out);
    assert!(k_after >= k_before);
    assert!(out > 0 && out < reserve_b);
}

#[test]
fn test_slippage_protection_enforced() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _a, _b) = setup(&env);

    let lp = Address::generate(&env);
    client.add_liquidity(&lp, &1_000_000i128, &1_000_000i128);

    let trader = Address::generate(&env);
    let amount_in = 50_000i128;
    let quoted = client.get_amount_out(&amount_in, &1_000_000i128, &1_000_000i128);

    // Requiring more than the quote must fail.
    let res = client.try_swap(&trader, &amount_in, &(quoted + 1), &true);
    assert_eq!(res, Err(Ok(SwapError::SlippageExceeded)));

    // Requiring exactly the quote must succeed.
    let out = client.swap(&trader, &amount_in, &quoted, &true);
    assert_eq!(out, quoted);
}

#[test]
fn test_lp_share_and_fee_rewards() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _a, _b) = setup(&env);

    let lp1 = Address::generate(&env);
    let lp2 = Address::generate(&env);
    client.add_liquidity(&lp1, &1_000_000i128, &1_000_000i128);
    client.add_liquidity(&lp2, &1_000_000i128, &1_000_000i128);

    let shares1 = client.get_lp_shares(&lp1);
    let shares2 = client.get_lp_shares(&lp2);
    assert_eq!(shares1, shares2);

    // Perform a swap that accrues fees to LPs.
    let trader = Address::generate(&env);
    client.swap(&trader, &100_000i128, &0i128, &true);

    let rewards1 = client.get_lp_rewards(&lp1);
    let rewards2 = client.get_lp_rewards(&lp2);
    assert!(rewards1 > 0);
    assert_eq!(rewards1, rewards2);
}

#[test]
fn test_price_oracle_from_reserves() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _a, _b) = setup(&env);

    let lp = Address::generate(&env);
    client.add_liquidity(&lp, &2_000_000i128, &1_000_000i128);

    // Price of A in terms of B should be reserve_b / reserve_a = 0.5
    let price = client.get_price();
    assert_eq!(price, 500_000i128); // scaled by 1e6
}

#[test]
fn test_price_impact_calculation() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _a, _b) = setup(&env);

    let lp = Address::generate(&env);
    client.add_liquidity(&lp, &1_000_000i128, &1_000_000i128);

    let small = client.get_price_impact(&1_000i128, &1_000_000i128, &1_000_000i128);
    let large = client.get_price_impact(&100_000i128, &1_000_000i128, &1_000_000i128);
    assert!(large > small);
}

#[test]
fn test_flash_swap_callback_verification() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _a, _b) = setup(&env);

    let lp = Address::generate(&env);
    client.add_liquidity(&lp, &1_000_000i128, &1_000_000i128);

    let borrower = Address::generate(&env);
    let amount = 100_000i128;
    let fee = client.get_flash_swap_fee(&amount);

    // Flash swap without repayment must fail verification.
    let res = client.try_flash_swap(&borrower, &amount, &0i128);
    assert_eq!(res, Err(Ok(SwapError::FlashSwapNotRepaid)));

    // Flash swap with full repayment (amount + fee) succeeds.
    let ok = client.flash_swap(&borrower, &amount, &(amount + fee));
    assert!(ok);
}

#[test]
fn test_impermanent_loss_tracking() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _a, _b) = setup(&env);

    let lp = Address::generate(&env);
    client.add_liquidity(&lp, &1_000_000i128, &1_000_000i128);

    let trader = Address::generate(&env);
    client.swap(&trader, &200_000i128, &0i128, &true);

    let il = client.get_impermanent_loss(&lp);
    assert!(il >= 0);
}

#[test]
fn test_price_manipulation_resistance() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _a, _b) = setup(&env);

    let lp = Address::generate(&env);
    client.add_liquidity(&lp, &1_000_000i128, &1_000_000i128);

    let attacker = Address::generate(&env);
    // Large swap should incur significant price impact, not free manipulation.
    let impact = client.get_price_impact(&500_000i128, &1_000_000i128, &1_000_000i128);
    assert!(impact > 0);

    let out = client.swap(&attacker, &500_000i128, &0i128, &true);
    let (reserve_a, reserve_b) = client.get_reserves();
    assert_eq!(reserve_a, 1_500_000);
    assert_eq!(reserve_b, 1_000_000 - out);
}
