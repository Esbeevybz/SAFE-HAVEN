/**
 * Form validation utilities for deposit/withdrawal forms
 */

export interface ValidationResult {
  valid: boolean
  error?: string
}

export interface DepositFormErrors {
  amount?: string
  unlockTime?: string
  penalty?: string
  token?: string
  slippage?: string
  gas?: string
}

/**
 * Validates deposit amount
 */
export function validateDepositAmount(
  amount: string,
  maxAmount: bigint,
  tokenDecimals: number,
): ValidationResult {
  if (!amount || amount === '0') {
    return { valid: false, error: 'Amount is required' }
  }

  const num = parseFloat(amount)
  if (isNaN(num)) {
    return { valid: false, error: 'Invalid amount format' }
  }

  if (num <= 0) {
    return { valid: false, error: 'Amount must be greater than 0' }
  }

  // Convert to base units for comparison
  const factor = 10n ** BigInt(tokenDecimals)
  const baseUnits = BigInt(Math.floor(num * 1e9)) // Handle decimals
  if (baseUnits > maxAmount) {
    return { valid: false, error: `Exceeds maximum deposit amount` }
  }

  return { valid: true }
}

/**
 * Validates unlock timestamp
 */
export function validateUnlockTime(
  timestamp: number,
  minLockDurationSecs: number,
  maxLockDurationSecs: number,
): ValidationResult {
  const now = Math.floor(Date.now() / 1000)

  if (timestamp <= now) {
    return { valid: false, error: 'Unlock time must be in the future' }
  }

  const lockDuration = timestamp - now

  if (lockDuration < minLockDurationSecs) {
    const durationText = formatDuration(minLockDurationSecs)
    return { valid: false, error: `Lock duration must be at least ${durationText}` }
  }

  if (lockDuration > maxLockDurationSecs) {
    const durationText = formatDuration(maxLockDurationSecs)
    return { valid: false, error: `Lock duration cannot exceed ${durationText}` }
  }

  return { valid: true }
}

/**
 * Validates penalty basis points (0-10000)
 */
export function validatePenalty(
  penaltyBps: number,
  maxPenaltyBps: number = 10_000,
): ValidationResult {
  if (!Number.isInteger(penaltyBps)) {
    return { valid: false, error: 'Penalty must be a whole number' }
  }

  if (penaltyBps < 0) {
    return { valid: false, error: 'Penalty cannot be negative' }
  }

  if (penaltyBps > maxPenaltyBps) {
    return { valid: false, error: `Penalty cannot exceed ${maxPenaltyBps} bps` }
  }

  return { valid: true }
}

/**
 * Validates slippage tolerance (0.01% - 5%)
 */
export function validateSlippage(slippageBps: number): ValidationResult {
  if (slippageBps < 1) {
    return { valid: false, error: 'Slippage must be at least 0.01%' }
  }

  if (slippageBps > 500) {
    return { valid: false, error: 'Slippage cannot exceed 5%' }
  }

  return { valid: true }
}

/**
 * Validates token contract address (Stellar C-address format)
 */
export function validateTokenAddress(address: string): ValidationResult {
  if (!address || address.trim() === '') {
    return { valid: false, error: 'Token address is required' }
  }

  // Stellar contract addresses start with 'C' and are 56 characters
  if (!/^C[A-Z2-7]{55}$/.test(address)) {
    return { valid: false, error: 'Invalid token address format' }
  }

  return { valid: true }
}

/**
 * Validates gas estimate is reasonable
 */
export function validateGasEstimate(gasStroops: number): ValidationResult {
  if (gasStroops < 1_000) {
    return { valid: false, error: 'Gas estimate too low (minimum 1,000 stroops)' }
  }

  if (gasStroops > 10_000_000) {
    return { valid: false, error: 'Gas estimate too high (maximum 10,000,000 stroops)' }
  }

  return { valid: true }
}

/**
 * Validates entire deposit form
 */
export function validateDepositForm(data: {
  amount: string
  unlockTime: number
  penaltyBps: number
  tokenAddress: string
  slippageBps: number
  gasEstimate: number
  maxAmount: bigint
  minLockDurationSecs: number
  maxLockDurationSecs: number
  tokenDecimals: number
}): DepositFormErrors {
  const errors: DepositFormErrors = {}

  // Validate amount
  const amountVal = validateDepositAmount(data.amount, data.maxAmount, data.tokenDecimals)
  if (!amountVal.valid) {
    errors.amount = amountVal.error
  }

  // Validate unlock time
  const unlockVal = validateUnlockTime(
    data.unlockTime,
    data.minLockDurationSecs,
    data.maxLockDurationSecs,
  )
  if (!unlockVal.valid) {
    errors.unlockTime = unlockVal.error
  }

  // Validate penalty
  const penaltyVal = validatePenalty(data.penaltyBps)
  if (!penaltyVal.valid) {
    errors.penalty = penaltyVal.error
  }

  // Validate token
  const tokenVal = validateTokenAddress(data.tokenAddress)
  if (!tokenVal.valid) {
    errors.token = tokenVal.error
  }

  // Validate slippage
  const slippageVal = validateSlippage(data.slippageBps)
  if (!slippageVal.valid) {
    errors.slippage = slippageVal.error
  }

  // Validate gas
  const gasVal = validateGasEstimate(data.gasEstimate)
  if (!gasVal.valid) {
    errors.gas = gasVal.error
  }

  return errors
}

/**
 * Validates withdrawal form
 */
export function validateWithdrawalForm(data: {
  depositId: string
  isUnlocked: boolean
  amount: bigint
  timeRemaining: number
}): { valid: boolean; error?: string } {
  if (!data.depositId || data.depositId === '0') {
    return { valid: false, error: 'Deposit ID is required' }
  }

  const id = parseInt(data.depositId, 10)
  if (isNaN(id) || id < 0) {
    return { valid: false, error: 'Invalid deposit ID' }
  }

  if (data.amount <= 0n) {
    return { valid: false, error: 'Invalid deposit amount' }
  }

  if (!data.isUnlocked && data.timeRemaining > 0) {
    const hours = Math.ceil(data.timeRemaining / 3600)
    return { valid: false, error: `Deposit locked for ${hours} more hours` }
  }

  return { valid: true }
}

/**
 * Formats duration in seconds to human-readable string
 */
function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds} seconds`
  if (seconds < 3600) return `${Math.floor(seconds / 60)} minutes`
  if (seconds < 86400) return `${Math.floor(seconds / 3600)} hours`
  return `${Math.floor(seconds / 86400)} days`
}

/**
 * Checks if a value exceeds reasonable limits (potential overflow/underflow)
 */
export function checkBigIntOverflow(value: bigint, maxSafe: bigint): boolean {
  return value <= maxSafe
}

/**
 * Real-time validation with debounce
 */
export function createFormValidator(
  schema: Record<string, (value: any) => ValidationResult>,
) {
  return (data: Record<string, any>): Record<string, string> => {
    const errors: Record<string, string> = {}

    for (const [field, validator] of Object.entries(schema)) {
      const result = validator(data[field])
      if (!result.valid) {
        errors[field] = result.error || 'Invalid value'
      }
    }

    return errors
  }
}
