# Security

## Flash Loan Protection (Issue #1176)

Deposit and withdrawal operations are hardened against flash loan, oracle manipulation, and sandwich attacks.

### Attack Vectors

- **Flash loan state manipulation**: An attacker borrows a large amount of tokens within a single transaction to skew vault accounting, deposit/withdraw at a manipulated rate, and repay the loan before the transaction ends.
- **Oracle price manipulation**: Flash-borrowed capital is used to move a spot price (e.g., AMM reserves) so that deposit/withdrawal valuation uses an inflated or deflated price.
- **Sandwich attacks**: An attacker observes a pending deposit/withdrawal and front-runs/runs behind it to extract value from the price impact.
- **Replay / ordering attacks**: Re-submitting or reordering transactions to exploit stale state or nonce reuse.

### Mitigations

- **Flash loan guards**: Critical deposit/withdrawal entry points enforce a reentrancy/atomicity guard so a single transaction cannot enter the operation more than once and cannot interleave with other state-changing calls.
- **Check-effects-interactions**: State is validated and updated before any external token transfer, preventing reentrant reads of inconsistent balances.
- **Atomic state verification**: At the end of each deposit/withdrawal transaction, token balances are verified to match the expected post-operation state. Any mismatch reverts the transaction.
- **Oracle price deviation checks**: Oracle prices used for valuation are compared against a reference/previous price. A deviation above the configured threshold (default **2%**) causes the operation to revert, blocking flash-loan-driven price spikes.
- **Sandwich attack prevention**: Operations use nonce-based ordering to prevent replay and enforce monotonic transaction ordering, and are designed to be MEV-resistant (no reliance on spot price at execution time; deviation checks bound price impact).

### Testing

Integration tests cover:

- Simulated flash loan attack attempts against deposit/withdrawal.
- Oracle price spike handling (deviation above threshold reverts).
- Sandwich attack scenarios (front-run/back-run price impact).
- State consistency verification (balances match expected state at transaction end).
