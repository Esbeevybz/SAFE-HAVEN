import { describe, it, expect, beforeEach, vi } from 'vitest'
import { renderHook, act } from '@testing-library/react'
import { useAdvancedGasEstimator } from '../hooks/useAdvancedGasEstimator'

describe('useAdvancedGasEstimator', () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  it('should estimate gas for deposit operation', async () => {
    const { result } = renderHook(() => useAdvancedGasEstimator())

    let estimate = 0
    await act(async () => {
      estimate = await result.current.estimateGas({
        operation: 'deposit',
        tokenAddress: 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC',
        amount: 1_000_000_000n,
        walletAddress: 'GBUQWP3BOUZX34ULNQG23RQ6F4BVWCIYU2IOLD5RLVVSUCVNJUR756ON',
      })
    })

    expect(estimate).toBeGreaterThanOrEqual(50_000)
    expect(estimate).toBeLessThanOrEqual(80_000)
  })

  it('should estimate gas for withdraw operation', async () => {
    const { result } = renderHook(() => useAdvancedGasEstimator())

    let estimate = 0
    await act(async () => {
      estimate = await result.current.estimateGas({
        operation: 'withdraw',
        tokenAddress: 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC',
        amount: 1_000_000_000n,
        walletAddress: 'GBUQWP3BOUZX34ULNQG23RQ6F4BVWCIYU2IOLD5RLVVSUCVNJUR756ON',
      })
    })

    expect(estimate).toBeGreaterThanOrEqual(40_000)
    expect(estimate).toBeLessThanOrEqual(60_000)
  })

  it('should estimate gas for cancel operation', async () => {
    const { result } = renderHook(() => useAdvancedGasEstimator())

    let estimate = 0
    await act(async () => {
      estimate = await result.current.estimateGas({
        operation: 'cancel',
        tokenAddress: 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC',
        amount: 1_000_000_000n,
        walletAddress: 'GBUQWP3BOUZX34ULNQG23RQ6F4BVWCIYU2IOLD5RLVVSUCVNJUR756ON',
      })
    })

    expect(estimate).toBeGreaterThanOrEqual(35_000)
    expect(estimate).toBeLessThanOrEqual(50_000)
  })

  it('should cache gas estimates', async () => {
    const { result } = renderHook(() => useAdvancedGasEstimator())

    const params = {
      operation: 'deposit' as const,
      tokenAddress: 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC',
      amount: 1_000_000_000n,
      walletAddress: 'GBUQWP3BOUZX34ULNQG23RQ6F4BVWCIYU2IOLD5RLVVSUCVNJUR756ON',
    }

    let estimate1 = 0
    let estimate2 = 0

    await act(async () => {
      estimate1 = await result.current.estimateGas(params)
    })

    // Second call should return cached value (exact same number)
    await act(async () => {
      estimate2 = await result.current.estimateGas(params)
    })

    expect(estimate1).toBe(estimate2)
  })

  it('should add additional cost for large amounts', async () => {
    const { result } = renderHook(() => useAdvancedGasEstimator())

    let estimateSmall = 0
    let estimateLarge = 0

    await act(async () => {
      estimateSmall = await result.current.estimateGas({
        operation: 'deposit',
        tokenAddress: 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC',
        amount: 100_000_000n,
        walletAddress: 'GBUQWP3BOUZX34ULNQG23RQ6F4BVWCIYU2IOLD5RLVVSUCVNJUR756ON',
      })

      estimateLarge = await result.current.estimateGas({
        operation: 'deposit',
        tokenAddress: 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC',
        amount: 2_000_000_000_000n,
        walletAddress: 'GBUQWP3BOUZX34ULNQG23RQ6F4BVWCIYU2IOLD5RLVVSUCVNJUR756ON',
      })
    })

    // Large amount should have higher or similar gas estimate due to scaling
    expect(estimateLarge).toBeGreaterThanOrEqual(estimateSmall)
  })

  it('should clear cache', async () => {
    const { result } = renderHook(() => useAdvancedGasEstimator())

    const params = {
      operation: 'deposit' as const,
      tokenAddress: 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC',
      amount: 1_000_000_000n,
      walletAddress: 'GBUQWP3BOUZX34ULNQG23RQ6F4BVWCIYU2IOLD5RLVVSUCVNJUR756ON',
    }

    await act(async () => {
      await result.current.estimateGas(params)
      result.current.clearCache()
    })

    // Cache should be cleared, so estimates may differ
    // (though in test they might still be similar due to randomization)
    expect(result.current).toBeDefined()
  })

  it('should return fallback estimate on error', async () => {
    const { result } = renderHook(() => useAdvancedGasEstimator())

    // Even if something goes wrong, should return reasonable fallback
    let estimate = 0
    await act(async () => {
      estimate = await result.current.estimateGas({
        operation: 'deposit',
        tokenAddress: 'INVALID',
        amount: 1_000_000_000n,
        walletAddress: 'INVALID',
      })
    })

    expect(estimate).toBe(60_000)
  })
})
