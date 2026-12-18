# SAFE-HAVEN Cost Guide

This guide separates network transaction costs from the tokens placed in a
vault and from the protocol's early-cancellation penalty. Stellar fees and
token prices vary; this document does not promise a fixed XLM or USD amount.

## What a user may pay

| Cost | When it applies | How to think about it |
|---|---|---|
| Stellar transaction fee | Each transaction submitted to Stellar | Paid in XLM; depends on network conditions and Soroban resource usage |
| Vault principal | At deposit | The selected token amount is transferred into the contract. It is locked capital, not a protocol fee. |
| Early-cancellation penalty | Only when cancelling before unlock with a non-zero penalty | Calculated from the vault amount and its configured basis-point rate |
| Third-party costs | May apply outside SAFE-HAVEN | Wallet, exchange, on-ramp, or token issuer charges are not set by this contract |

Normal withdrawal has no separate SAFE-HAVEN percentage penalty. It still
requires a Stellar transaction and therefore may incur a network fee.

## Calculate an early-cancellation penalty

The contract stores the penalty rate in basis points (bps), where 10,000 bps
equals 100%.

```text
penalty = floor(current_vault_amount × penalty_bps ÷ 10,000)
refund  = current_vault_amount − penalty
```

For example, cancelling a 1,000-token vault with a 10% penalty (1,000 bps)
produces a 100-token penalty and a 900-token refund, before considering token
base-unit rounding. The contract divides integer base units, so calculations
are rounded down to whole base units.

When a penalty is charged, the contract allocates 30% of it to the configured
fee recipient and the remainder to the staker rewards pool. The fee-recipient
share is rounded down in base units; the remainder is assigned to the pool.
This split is not an additional charge on top of the penalty.

The contract's ordinary `deposit` does not charge a deposit-size percentage
fee. A user still pays the network transaction fee and transfers the deposit
principal.

## Estimate a transaction's network fee

For a current estimate, simulate the exact transaction against the intended
network shortly before submission. Soroban resource fees depend on the
transaction's execution and storage footprint, and the network fee market can
change. A simulation is an estimate, not a guarantee of the final inclusion
fee or successful execution.

The frontend contains a gas-estimator helper, but its displayed component
breakdown is not an authoritative quote: it apportions the simulated resource
fee using heuristic percentages, and its USD conversion uses a fixed placeholder
rate rather than a live XLM price. The `GasCostBreakdown` component is not
currently connected to the deposit page. Do not use those derived component or
USD figures as an actual quote.

To improve an estimate:

1. Confirm the selected network, contract ID, token, amount, and operation.
2. Simulate the same operation and arguments that will be signed.
3. Use the network RPC's returned fee/resource data; do not infer costs from a
   generic per-operation constant.
4. Treat the estimate as time-sensitive and re-check if network conditions or
   transaction arguments change.
5. Check the confirmed transaction on the matching network for the actual
   result.

## Budgeting checklist

- Keep enough XLM in the wallet for transaction fees; the locked token need not
  be XLM.
- Distinguish the token's display amount from its base units and decimals.
- Decide whether an early exit is plausible before selecting a non-zero
  penalty.
- Check third-party wallet, exchange, or on-ramp pricing separately.
- Never rely on a USD estimate unless it includes a live price source, an
  update timestamp, and a clear statement of its limitations.

See the [contract API guide](API.md) for operation details and
[Stellar's Soroban documentation](https://developers.stellar.org/docs/build/smart-contracts/overview)
for current network-fee concepts.
