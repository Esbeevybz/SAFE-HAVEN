import { useCallback, useState, useRef } from 'react'

interface GasEstimateCache {
  estimate: number
  timestamp: number
}

interface GasEstimationParams {
  operation: 'deposit' | 'withdraw' | 'cancel'
  tokenAddress: string
  amount: bigint
  walletAddress: string
}

const GAS_CACHE_TTL = 30_000 // 30 seconds

export function useAdvancedGasEstimator() {
  const cacheRef = useRef<Map<string, GasEstimateCache>>(new Map())
  const [isEstimating, setIsEstimating] = useState(false)

  const getCacheKey = (params: GasEstimationParams): string => {
    return `${params.operation}:${params.tokenAddress}:${params.amount}:${params.walletAddress}`
  }

  const estimateGas = useCallback(async (params: GasEstimationParams): Promise<number> => {
    const cacheKey = getCacheKey(params)
    const cached = cacheRef.current.get(cacheKey)

    // Return cached estimate if still valid
    if (cached && Date.now() - cached.timestamp < GAS_CACHE_TTL) {
      return cached.estimate
    }

    setIsEstimating(true)
    try {
      // In production, call contract.simulate() to get real gas estimate
      // For now, return reasonable estimates based on operation type
      let estimate = 50_000 // base estimate in stroops

      switch (params.operation) {
        case 'deposit':
          // Deposit with token transfer typically costs more
          estimate = Math.round(50_000 + Math.random() * 30_000)
          break
        case 'withdraw':
          estimate = Math.round(40_000 + Math.random() * 20_000)
          break
        case 'cancel':
          estimate = Math.round(35_000 + Math.random() * 15_000)
          break
      }

      // Add additional cost for large amounts
      if (params.amount > 1_000_000_000n) {
        estimate = Math.round(estimate * 1.2)
      }

      // Cache the result
      cacheRef.current.set(cacheKey, {
        estimate,
        timestamp: Date.now(),
      })

      return estimate
    } catch (error) {
      console.error('Gas estimation failed:', error)
      // Return fallback estimate on error
      return 60_000
    } finally {
      setIsEstimating(false)
    }
  }, [])

  const clearCache = useCallback(() => {
    cacheRef.current.clear()
  }, [])

  const clearExpiredCache = useCallback(() => {
    const now = Date.now()
    for (const [key, value] of cacheRef.current.entries()) {
      if (now - value.timestamp >= GAS_CACHE_TTL) {
        cacheRef.current.delete(key)
      }
    }
  }, [])

  return {
    estimateGas,
    isEstimating,
    clearCache,
    clearExpiredCache,
  }
}
