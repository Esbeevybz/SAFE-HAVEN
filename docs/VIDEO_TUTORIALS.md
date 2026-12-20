# SAFE-HAVEN Video Tutorials

This is the project's video content library and recording plan. The entries below
are ready-to-record tutorials, not links to published videos. Add a public video
URL and recording date to an entry only after the video has been reviewed and
published.

## Library

| Tutorial | Audience | Target length | Status |
|---|---|---:|---|
| [Connect a wallet and create a testnet vault](#1-connect-a-wallet-and-create-a-testnet-vault) | New users | 5–7 min | Script ready; recording needed |
| [Withdraw or cancel a vault](#2-withdraw-or-cancel-a-vault) | Vault owners | 4–6 min | Script ready; recording needed |
| [Run SAFE-HAVEN locally](#3-run-safe-haven-locally) | Contributors | 6–9 min | Script ready; recording needed |

## 1. Connect a wallet and create a testnet vault

**Goal:** Demonstrate a first deposit without putting real funds at risk.

**Before recording:** Use a testnet deployment, a test wallet, and test assets.
Verify the app's selected network and contract ID on screen. Never show a seed
phrase, private key, or wallet recovery material.

**Chapters**

1. **0:00 — What the vault does.** Explain that tokens are held by a Soroban
   contract until the selected unlock condition is met.
2. **0:35 — Check the network.** Show the network selector and confirm testnet
   before connecting the wallet.
3. **1:20 — Connect and choose a token.** Connect the test wallet and verify
   the token contract and available test balance.
4. **2:20 — Set amount, unlock, and penalty.** Explain that lock duration must
   meet the contract's minimum and maximum, and that an early-exit penalty is
   selected at deposit time.
5. **4:00 — Review and authorize.** Review the transaction details, explain
   that the wallet prompts for authorization, then submit the test transaction.
6. **5:30 — Verify the vault.** Show the resulting deposit in the dashboard and
   how to find its transaction in the network explorer.

**Closing:** Link to the [user onboarding guide](USER_ONBOARDING.md) and remind
viewers to verify the network and token before authorizing transactions.

## 2. Withdraw or cancel a vault

**Goal:** Explain the difference between withdrawing after unlock and cancelling
before unlock.

**Chapters**

1. **0:00 — Find a vault.** Identify its token, amount, deposit ID, and unlock.
2. **0:45 — Withdraw after unlock.** Show the normal withdrawal path and explain
   that the contract checks the configured timestamp or ledger sequence.
3. **2:00 — Understand early cancellation.** Show the cancellation confirmation
   and calculate the penalty from the vault's amount and basis-point rate.
4. **3:30 — Review the result.** Verify the transaction and explain that the
   remaining amount is returned while the penalty is distributed according to
   the contract's configured split.

**Safety note:** Do not imply that a cancellation can be undone. Show the
displayed penalty and resulting refund before confirming.

## 3. Run SAFE-HAVEN locally

**Goal:** Give a contributor a reproducible local starting point.

**Chapters**

1. **0:00 — Prerequisites.** Show the repository and the Rust, Stellar CLI, and
   Node.js requirements from the development guides.
2. **1:00 — Run contract tests.** From the repository root, run
   `cargo test --features testutils`.
3. **2:30 — Start the local environment.** Explain what `make dev` builds,
   deploys, configures, and starts; confirm local-only settings before running.
4. **5:00 — Explore the code.** Point to the contract entry points, frontend
   pages, and the [API documentation](API.md).
5. **7:00 — Make a small change.** Show the relevant focused test or build
   command and direct contributors to the repository's contribution guide.

## Recording and publishing checklist

- Use the current supported deployment and verify every on-screen instruction.
- Record with a disposable test wallet and testnet assets; redact personal data.
- Include captions and a transcript, and make important steps understandable
  without audio.
- Link to maintained documentation rather than embedding secrets, addresses, or
  network settings that may become stale.
- Record the source revision, reviewer, publication URL, and review date when a
  video is published.
- Recheck published tutorials after changes to wallet flows, contract behavior,
  or network configuration.
