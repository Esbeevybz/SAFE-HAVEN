# Timestamp locks and ledger locks

SAFE-HAVEN supports two unlock conditions. Both are enforced by the contract;
they differ in the value that must be reached before a withdrawal succeeds.

## Timestamp-based locks

`deposit` stores an unlock timestamp. On withdrawal, the contract compares it
with the current ledger timestamp. This is the natural choice when an unlock
should correspond to a calendar date and time.

The timestamp comes from Stellar ledger close time, not a continuously
advancing wall clock. Ledgers close roughly every five seconds, so a displayed
time is an approximation of when a transaction can first succeed. The exact
authorization condition remains the on-chain timestamp comparison.

## Ledger-based locks

`deposit_by_ledger` stores an unlock ledger sequence. Withdrawal becomes
available when the current sequence reaches that value. Choose it when the
desired condition is tied to network progression rather than a calendar time.

The frontend may estimate the wait in seconds using the network's nominal
ledger interval. That is a display estimate, not a guarantee: actual ledger
close times vary.

## Choosing between them

| Need | Prefer |
|---|---|
| Specify a target date/time | Timestamp lock |
| Specify a target ledger sequence | Ledger lock |
| Estimate a human-readable wait for a ledger lock | Treat the displayed value as approximate |

For either model, a withdrawal before the configured threshold is rejected.
Both lock types can be cancelled early if the vault's penalty rules permit it;
review the penalty and refund before authorizing cancellation.

See the contract's [API guide](../API.md) for the full parameters and
[time-estimation notes](../../README.md#ledger-based-deposit-time-estimation-precision--confidence)
for ledger-specific limitations.
