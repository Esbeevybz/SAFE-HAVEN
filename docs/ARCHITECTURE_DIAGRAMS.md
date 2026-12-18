# SAFE-HAVEN Architecture Diagrams

These diagrams describe the current user-facing deposit flow and contract
boundaries. They are maintained as Mermaid source so changes can be reviewed
alongside the implementation.

## Component view

```mermaid
flowchart LR
    U[User] --> UI[React frontend]
    UI --> W[Connected wallet]
    UI --> RPC[Soroban RPC]
    W -->|Signs authorized transaction| UI
    UI -->|Simulate, submit, query| RPC
    RPC --> C[SAFE-HAVEN Soroban contract]
    C -->|Transfer tokens| T[SEP-41 token contract]
    C -->|Vault and protocol state| S[(Soroban contract storage)]
    C -->|Events| L[Stellar ledger]
    L --> RPC
    RPC -->|Results and query data| UI
```

The frontend does not custody user signing keys. The wallet authorizes
transactions; the contract enforces deposit and withdrawal rules. RPC provides
simulation, submission, and read access to network state.

## Deposit transaction sequence

```mermaid
sequenceDiagram
    actor User
    participant UI as SAFE-HAVEN frontend
    participant Wallet as Connected wallet
    participant RPC as Soroban RPC
    participant Contract as SAFE-HAVEN contract
    participant Token as SEP-41 token contract

    User->>UI: Enter token, amount, unlock, penalty
    UI->>RPC: Simulate contract call
    RPC-->>UI: Simulation result and resource estimate
    UI->>Wallet: Request transaction authorization
    Wallet-->>UI: Signed transaction
    UI->>RPC: Submit signed transaction
    RPC->>Contract: Execute deposit
    Contract->>Token: Transfer amount to vault
    Contract->>Contract: Store vault entry and publish event
    RPC-->>UI: Transaction status/result
    UI->>RPC: Query vault state
    RPC-->>UI: Deposit data
    UI-->>User: Show confirmed vault
```

Simulation is not submission or confirmation. The UI should show the confirmed
transaction outcome, and an ambiguous timeout should be resolved by checking
the transaction status before retrying.

## Deposit lifecycle

```mermaid
stateDiagram-v2
    [*] --> Submitted: Authorized deposit included
    Submitted --> Locked: Vault entry stored
    Locked --> Withdrawn: Unlock threshold reached
    Locked --> Cancelled: Early cancellation accepted
    Withdrawn --> [*]
    Cancelled --> [*]
```

An early cancellation applies the penalty stored with that deposit. A normal
withdrawal is only available after the timestamp or ledger threshold is met.
The contract may also reject an operation when paused or when its other
validation checks fail.
