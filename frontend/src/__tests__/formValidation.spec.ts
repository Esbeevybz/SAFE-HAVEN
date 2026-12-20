import { describe, it, expect } from 'vitest'
import {
  validateDepositAmount,
  validateUnlockTime,
  validatePenalty,
  validateSlippage,
  validateTokenAddress,
  validateGasEstimate,
  validateWithdrawalForm,
} from '../lib/formValidation'

describe('Form Validation', () => {
  describe('validateDepositAmount', () => {
    const maxAmount = 1_000_000_000_000_000n

    it('should reject empty amount', () => {
      const result = validateDepositAmount('', maxAmount, 7)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('required')
    })

    it('should reject zero amount', () => {
      const result = validateDepositAmount('0', maxAmount, 7)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('greater than 0')
    })

    it('should reject negative amount', () => {
      const result = validateDepositAmount('-10', maxAmount, 7)
      expect(result.valid).toBe(false)
    })

    it('should reject non-numeric input', () => {
      const result = validateDepositAmount('abc', maxAmount, 7)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('Invalid')
    })

    it('should accept valid amount', () => {
      const result = validateDepositAmount('100', maxAmount, 7)
      expect(result.valid).toBe(true)
    })

    it('should reject amount exceeding maximum', () => {
      const result = validateDepositAmount('2000000000', maxAmount, 7)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('maximum')
    })
  })

  describe('validateUnlockTime', () => {
    const minDuration = 60 // 1 minute
    const maxDuration = 157_788_000 // ~5 years

    it('should reject past timestamp', () => {
      const pastTime = Math.floor(Date.now() / 1000) - 3600
      const result = validateUnlockTime(pastTime, minDuration, maxDuration)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('future')
    })

    it('should reject too soon unlock', () => {
      const soonTime = Math.floor(Date.now() / 1000) + 10 // 10 seconds
      const result = validateUnlockTime(soonTime, minDuration, maxDuration)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('at least')
    })

    it('should accept valid unlock time', () => {
      const validTime = Math.floor(Date.now() / 1000) + 86400 * 30 // 30 days
      const result = validateUnlockTime(validTime, minDuration, maxDuration)
      expect(result.valid).toBe(true)
    })

    it('should reject too distant future unlock', () => {
      const distantTime = Math.floor(Date.now() / 1000) + maxDuration + 86400
      const result = validateUnlockTime(distantTime, minDuration, maxDuration)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('cannot exceed')
    })
  })

  describe('validatePenalty', () => {
    it('should accept zero penalty', () => {
      const result = validatePenalty(0)
      expect(result.valid).toBe(true)
    })

    it('should accept valid penalty', () => {
      const result = validatePenalty(100) // 1%
      expect(result.valid).toBe(true)
    })

    it('should accept maximum penalty', () => {
      const result = validatePenalty(10_000) // 100%
      expect(result.valid).toBe(true)
    })

    it('should reject negative penalty', () => {
      const result = validatePenalty(-100)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('negative')
    })

    it('should reject penalty exceeding maximum', () => {
      const result = validatePenalty(10_001)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('exceed')
    })

    it('should reject non-integer penalty', () => {
      const result = validatePenalty(100.5)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('whole number')
    })
  })

  describe('validateSlippage', () => {
    it('should accept minimum slippage', () => {
      const result = validateSlippage(1) // 0.01%
      expect(result.valid).toBe(true)
    })

    it('should accept typical slippage', () => {
      const result = validateSlippage(50) // 0.5%
      expect(result.valid).toBe(true)
    })

    it('should accept maximum slippage', () => {
      const result = validateSlippage(500) // 5%
      expect(result.valid).toBe(true)
    })

    it('should reject too low slippage', () => {
      const result = validateSlippage(0)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('at least')
    })

    it('should reject too high slippage', () => {
      const result = validateSlippage(501)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('cannot exceed')
    })
  })

  describe('validateTokenAddress', () => {
    it('should accept valid token address', () => {
      const result = validateTokenAddress('CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC')
      expect(result.valid).toBe(true)
    })

    it('should reject empty address', () => {
      const result = validateTokenAddress('')
      expect(result.valid).toBe(false)
      expect(result.error).toContain('required')
    })

    it('should reject non-contract address', () => {
      const result = validateTokenAddress('GBUQWP3BOUZX34ULNQG23RQ6F4BVWCIYU2IOLD5RLVVSUCVNJUR756ON')
      expect(result.valid).toBe(false)
      expect(result.error).toContain('Invalid')
    })

    it('should reject too short address', () => {
      const result = validateTokenAddress('C1234567')
      expect(result.valid).toBe(false)
    })

    it('should reject invalid characters', () => {
      const result = validateTokenAddress('C1234567890ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890ABCDEFGHIJK')
      expect(result.valid).toBe(false)
    })
  })

  describe('validateGasEstimate', () => {
    it('should accept reasonable gas estimate', () => {
      const result = validateGasEstimate(50_000)
      expect(result.valid).toBe(true)
    })

    it('should reject too low gas estimate', () => {
      const result = validateGasEstimate(500)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('too low')
    })

    it('should reject too high gas estimate', () => {
      const result = validateGasEstimate(20_000_000)
      expect(result.valid).toBe(false)
      expect(result.error).toContain('too high')
    })
  })

  describe('validateWithdrawalForm', () => {
    it('should validate complete withdrawal form', () => {
      const result = validateWithdrawalForm({
        depositId: '1',
        isUnlocked: true,
        amount: 1_000_000n,
        timeRemaining: 0,
      })
      expect(result.valid).toBe(true)
    })

    it('should reject empty deposit ID', () => {
      const result = validateWithdrawalForm({
        depositId: '',
        isUnlocked: true,
        amount: 1_000_000n,
        timeRemaining: 0,
      })
      expect(result.valid).toBe(false)
      expect(result.error).toContain('required')
    })

    it('should reject non-unlocked deposit', () => {
      const result = validateWithdrawalForm({
        depositId: '1',
        isUnlocked: false,
        amount: 1_000_000n,
        timeRemaining: 3600,
      })
      expect(result.valid).toBe(false)
      expect(result.error).toContain('locked')
    })

    it('should reject invalid deposit ID', () => {
      const result = validateWithdrawalForm({
        depositId: 'abc',
        isUnlocked: true,
        amount: 1_000_000n,
        timeRemaining: 0,
      })
      expect(result.valid).toBe(false)
      expect(result.error).toContain('Invalid')
    })

    it('should reject zero amount', () => {
      const result = validateWithdrawalForm({
        depositId: '1',
        isUnlocked: true,
        amount: 0n,
        timeRemaining: 0,
      })
      expect(result.valid).toBe(false)
    })
  })
})
