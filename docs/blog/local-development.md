# Develop and test SAFE-HAVEN locally

This guide covers the repository's documented test command and local developer
environment. It assumes the required Rust toolchain, Stellar CLI, and frontend
dependencies are available.

## Run contract tests

From the repository root:

```bash
cargo test --features testutils
```

The root `Makefile` exposes the same test suite as `make test`. To check
formatting and linting as well, use the relevant documented Makefile targets:

```bash
make fmt-check
make lint
```

## Start the local app

The `make dev` target builds the contract, starts a local Stellar network,
deploys and initializes the contract, writes its local frontend configuration,
and starts the Vite development server. Review the target in the root
[`Makefile`](../../Makefile) before running it because it starts local
processes and writes `frontend/.env`.

When the app is ready, open `http://localhost:5173`. The local network and test
wallet are for development; do not put production credentials in local
configuration or recordings.

## Find the relevant code

- Contract entry points and validation: `contracts/safe-haven/src/contract.rs`
- Frontend transaction construction and RPC helpers:
  `frontend/src/lib/stellar.ts`
- Deposit form and submission flow: `frontend/src/pages/DepositPage.tsx`
- Public signatures and CLI calls: [API guide](../API.md)

For contribution requirements and review conventions, see
[`CONTRIBUTING.md`](../../CONTRIBUTING.md).
