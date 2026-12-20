# From wallet action to confirmed deposit

A deposit crosses several boundaries: the user interface prepares arguments, a
wallet authorizes a transaction, Soroban simulates and submits it, and the
contract transfers tokens and records the vault. Understanding those boundaries
helps developers troubleshoot failures without confusing a simulation with a
completed transaction.

## The path through the system

1. **The user reviews the deposit.** The deposit page validates the entered
   amount, token address, unlock time, and penalty before enabling submission.
2. **The frontend builds the contract call.** The frontend converts the amount
   into token base units and encodes the contract arguments. See
   [`DepositPage.tsx`](../../frontend/src/pages/DepositPage.tsx) and
   [`stellar.ts`](../../frontend/src/lib/stellar.ts).
3. **The wallet authorizes the transaction.** The connected wallet signs the
   transaction envelope. The application cannot submit an authorized deposit
   without the required user authorization.
4. **Soroban simulates and submits.** Simulation checks whether the call can be
   executed and returns resource information. Submission is a separate step;
   the final result must be checked before treating the operation as complete.
5. **The contract validates and applies state.** The deposit entry point checks
   authorization, contract state, amount and lock bounds, then transfers the
   selected token into the contract and writes the deposit record.
6. **The application refreshes the vault view.** The confirmed result and
   subsequent contract queries are used to show the user's vault.

## Simulation is not confirmation

A successful simulation is useful for validation and resource estimation, but
it does not mean that a transaction has been signed, included in a ledger, or
confirmed. Conversely, an RPC timeout during submission does not prove that the
transaction failed. Check the transaction status before retrying an operation
whose outcome is uncertain.

## Where to look when debugging

- **Invalid inputs:** check frontend validation and the corresponding contract
  error.
- **Authorization errors:** confirm the correct wallet is connected and that
  the wallet approved the transaction.
- **Simulation failures:** inspect the RPC simulation result and verify network,
  contract ID, token contract, and encoded arguments.
- **Submission or timeout:** look up the transaction hash on the matching
  network before attempting another deposit.
- **Unexpected vault state:** query the deployed contract and compare its
  network and contract ID with the frontend configuration.

For exact function signatures and CLI examples, see the
[API reference](../API.md) and [API examples](../API_EXAMPLES.md).
