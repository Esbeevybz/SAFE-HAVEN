// ============================================================
//  Shared TypeScript types — mirrors the Soroban contract types
// ============================================================

/** Mirrors the Rust VaultEntry struct */
export interface VaultEntry {
  token: string       // Stellar address
  amount: bigint      // in token base units (stroops for XLM)
  unlockTime: number  // Unix timestamp (seconds)
  depositor: string   // Stellar address
  penaltyBps: number  // 0–10_000 (basis points)
  compoundFrequencySecs: number  // Compound interest frequency (0 = no compounding)
  lastAccrualTimestamp: number   // Last compound accrual timestamp
}

/** Available ways to plan a withdrawal */
export type WithdrawalStrategy = 'lump-sum' | 'linear' | 'cliff'

/** A deposit with its ID attached */
export interface Deposit extends VaultEntry {
  depositId: number
  /** Seconds remaining until unlock (0 if unlocked, null during initial load) */
  timeRemaining: number | null
  /**
   * Whether the chain has confirmed this deposit is truly unlocked.
   *
   * - `true`  for all freshly-loaded deposits (timeRemaining was computed from
   *           a live getLedgerTime() call, so the value is chain-authoritative).
   * - `true`  after a getTimeRemaining() call confirms the value is 0.
   * - `false` while the local ticker has just ticked down to 0 but a chain
   *           re-verification is still in-flight. The Withdraw button must be
   *           hidden while this is false to prevent premature FundsStillLocked
   *           errors due to clock drift or tab-throttling.
   */
  unlockVerified: boolean
}

/** Result of wallet connection */
export interface WalletInfo {
  address: string
  displayAddress: string
  networkMismatch?: boolean  // True if wallet network differs from app network
  walletNetwork?: string     // Network passphrase from Freighter (for display)
}

/** Tab pages */
export type PageTab = 'dashboard' | 'deposit' | 'withdraw' | 'yield' | 'settings' | 'admin' | 'logs'
export type PageTab = 'dashboard' | 'deposit' | 'withdraw' | 'yield' | 'settings' | 'admin' | 'analytics'
export type PageTab = 'dashboard' | 'deposit' | 'withdraw' | 'yield' | 'settings' | 'admin' | 'proposals'

/** Proposal status */
export type ProposalStatus = 'review' | 'voting' | 'approved' | 'executed' | 'vetoed'

/** Governance proposal */
export interface Proposal {
  id: number
  title: string
  description: string
  proposer: string                      // Stellar address
  status: ProposalStatus
  approvalVotes: number
  rejectionVotes: number
  vetoVotes: number
  diffUrl: string                       // Link to code diff
  auditUrl: string                      // Link to audit/review
  reviewUrl: string                     // Link to reviewer's comments (optional)
  createdAt: number                     // Unix timestamp (seconds)
  approvedAt?: number                   // Unix timestamp when approved (optional)
  userVote?: boolean                    // true = approved, false = rejected (optional, undefined = not voted)
}

/** User vote on a proposal */
export interface Vote {
  proposalId: number
  voter: string                         // Stellar address
  approve: boolean                      // true = approve, false = reject
  comment?: string                      // Optional comment
  timestamp: number                     // Unix timestamp (seconds)
}

export type RecoveryContactType = 'email' | 'wallet'

export interface RecoveryContact {
  id: string
  type: RecoveryContactType
  value: string
  addedAt: number
}

export interface RecoveryRequest {
  recoveryContactId: string
  newWallet: string
  verificationCode: string
  initiatedAt: number
  unlockAt: number
  verifiedAt: number | null
}

/** Loading states for async operations */
export type TxStatus = 'idle' | 'signing' | 'submitting' | 'confirming' | 'success' | 'error'

/** Contract call result wrapper */
export interface ContractResult<T> {
  success: boolean
  data?: T
  error?: string
  txHash?: string
}

/** Discriminated union for wallet signing results */
export type SigningResult = 
  | { signed: true; xdr: string }           // Successfully signed
  | { signed: false; rejected: true }       // User rejected the signing request
  | { signed: false; rejected: false; error: string } // Signing failed with error

/**
 * Mirrors the Rust SustainabilityMetrics struct.
 *
 * Returned by `get_sustainability_metrics(deposit_id)` for a single deposit.
 * All carbon values are expressed in grams of CO2 equivalent (g CO2e).
 */
export interface SustainabilityMetrics {
  depositId: number
  depositor: string                  // Stellar address
  carbonFootprint: bigint            // grams CO2e
  renewableEnergyPercent: number     // 0–100
  carbonOffsetGrams: bigint          // grams CO2e
  timestamp: number                  // Unix timestamp (seconds)
}

/**
 * Mirrors the Rust SustainabilityReport struct.
 *
 * Returned by `generate_sustainability_report(depositor)` for a depositor.
 * All carbon values are expressed in grams of CO2 equivalent (g CO2e).
 */
export interface SustainabilityReport {
  depositor: string                        // Stellar address
  totalCarbonFootprint: bigint             // grams CO2e
  averageRenewableEnergyPercent: number    // 0–100
  totalCarbonOffset: bigint                // grams CO2e
  activeDepositCount: number
  reportTimestamp: number                  // live ledger timestamp (seconds)
}
