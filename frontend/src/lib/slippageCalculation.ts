/**
 * Slippage calculation and protection utilities
 */

export interface SlippageResult {
  expectedAmount: bigint
  minimumAmount: bigint
  maximumSlippage: bigint
  slippagePercent: number
}

/**
 * Calculates expected amount after slippage
 */
export function calculateSlippage(
  inputAmount: bigint,
  slippageBps: number,
): SlippageResult {
  if (inputAmount <= 0n) {
    return {
      expectedAmount: 0n,
      minimumAmount: 0n,
      maximumSlippage: 0n,
      slippagePercent: 0,
    }
  }

  // slippageBps is in basis points (1 bps = 0.01%)
  // minimumAmount = inputAmount * (1 - slippage/10000)
  const divisor = 10_000n
  const slippageAmount = (inputAmount * BigInt(slippageBps)) / divisor
  const minimumAmount = inputAmount - slippageAmount

  return {
    expectedAmount: inputAmount,
    minimumAmount,
    maximumSlippage: slippageAmount,
    slippagePercent: slippageBps / 100,
  }
}

/**
 * Verifies output is within slippage tolerance
 */
export function verifySlippage(
  expectedAmount: bigint,
  actualAmount: bigint,
  slippageBps: number,
): { valid: boolean; actualSlippage: number; message?: string } {
  if (actualAmount > expectedAmount) {
    return {
      valid: true,
      actualSlippage: 0,
      message: 'Received more than expected',
    }
  }

  const divisor = 10_000n
  const allowedSlippage = (expectedAmount * BigInt(slippageBps)) / divisor
  const actualSlippage = expectedAmount - actualAmount

  if (actualSlippage <= allowedSlippage) {
    return {
      valid: true,
      actualSlippage: Number((actualSlippage * 10_000n) / expectedAmount),
    }
  }

  return {
    valid: false,
    actualSlippage: Number((actualSlippage * 10_000n) / expectedAmount),
    message: `Slippage exceeds tolerance: ${(Number(actualSlippage) / 1e7).toFixed(7)} tokens lost`,
  }
}

/**
 * Calculates optimal slippage for given volatility
 */
export function getRecommendedSlippage(
  recentPriceVolatility: number, // 0-1 scale
  transactionCost: number, // in bps
): number {
  // Base slippage
  let slippage = 50 // 0.5%

  // Increase for high volatility
  if (recentPriceVolatility > 0.5) {
    slippage += 50 // Add 0.5%
  }
  if (recentPriceVolatility > 0.75) {
    slippage += 50 // Add another 0.5%
  }

  // Add transaction cost buffer
  slippage += Math.ceil(transactionCost / 10)

  // Cap at reasonable maximum
  return Math.min(slippage, 500) // Max 5%
}

/**
 * Calculates price impact from output amount
 */
export function calculatePriceImpact(
  inputAmount: bigint,
  outputAmount: bigint,
  spotPrice: number, // output per input
): number {
  if (inputAmount === 0n) return 0

  // Expected output at spot price
  const expectedOutput = Number(inputAmount) * spotPrice

  // Actual impact
  const impact = (expectedOutput - Number(outputAmount)) / expectedOutput

  return Math.max(0, Math.min(1, impact)) // Clamp 0-1
}

/**
 * Formats slippage as string for display
 */
export function formatSlippage(slippageBps: number): string {
  const percent = (slippageBps / 100).toFixed(2)
  return `${percent}%`
}

/**
 * Suggests slippage tier based on transaction size
 */
export function suggestSlippageTier(
  transactionAmount: bigint,
  totalLiquidity: bigint,
): 'low' | 'medium' | 'high' {
  if (totalLiquidity === 0n) return 'high'

  const percentOfLiquidity = Number(transactionAmount) / Number(totalLiquidity)

  if (percentOfLiquidity < 0.01) return 'low' // < 1%
  if (percentOfLiquidity < 0.05) return 'medium' // < 5%
  return 'high' // >= 5%
}

/**
 * Gets slippage limits for a given tier
 */
export function getSlippageLimits(tier: 'low' | 'medium' | 'high'): {
  recommended: number
  min: number
  max: number
} {
  const limits = {
    low: { recommended: 25, min: 1, max: 50 },
    medium: { recommended: 50, min: 25, max: 150 },
    high: { recommended: 100, min: 50, max: 500 },
  }
  return limits[tier]
}

/**
 * Validates slippage against limits
 */
export function validateSlippageLimits(
  slippageBps: number,
  tierLimits: { recommended: number; min: number; max: number },
): { valid: boolean; warning?: string } {
  if (slippageBps < tierLimits.min) {
    return {
      valid: false,
      warning: `Slippage too low. Minimum: ${formatSlippage(tierLimits.min)}`,
    }
  }

  if (slippageBps > tierLimits.max) {
    return {
      valid: false,
      warning: `Slippage too high. Maximum: ${formatSlippage(tierLimits.max)}`,
    }
  }

  if (slippageBps > tierLimits.recommended) {
    return {
      valid: true,
      warning: `Above recommended. Suggested: ${formatSlippage(tierLimits.recommended)}`,
    }
  }

  return { valid: true }
}

/**
 * Calculates partial fills and effective slippage
 */
export interface PartialFillResult {
  filled: bigint
  remaining: bigint
  averagePrice: number
  totalSlippage: number
}

export function calculatePartialFills(
  targetAmount: bigint,
  fills: Array<{ amount: bigint; price: number }>,
): PartialFillResult {
  let filled = 0n
  let totalCost = 0

  for (const fill of fills) {
    if (filled >= targetAmount) break

    const remaining = targetAmount - filled
    const fillAmount = filled + fill.amount > targetAmount ? remaining : fill.amount

    filled += fillAmount
    totalCost += Number(fillAmount) * fill.price
  }

  const averagePrice = filled === 0n ? 0 : totalCost / Number(filled)
  const totalSlippage = filled === 0n ? 0 : (totalCost - Number(targetAmount)) / totalCost

  return {
    filled,
    remaining: targetAmount - filled,
    averagePrice,
    totalSlippage: Math.max(0, totalSlippage),
  }
}
