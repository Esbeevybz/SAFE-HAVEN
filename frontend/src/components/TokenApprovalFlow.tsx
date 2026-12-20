import { useEffect, useState } from 'react'
import toast from 'react-hot-toast'
import { baseUnitsToAmount } from '../lib/format'

interface TokenApprovalFlowProps {
  tokenAddress: string
  requiredAmount: bigint
  tokenDecimals: number
  tokenSymbol?: string
  walletAddress?: string
  onApprovalComplete: () => void
  isOpen: boolean
}

type ApprovalStep = 'check' | 'prompt' | 'signing' | 'confirming' | 'complete' | 'error'

export function TokenApprovalFlow({
  tokenAddress,
  requiredAmount,
  tokenDecimals,
  tokenSymbol = 'Token',
  walletAddress,
  onApprovalComplete,
  isOpen,
}: TokenApprovalFlowProps) {
  const [step, setStep] = useState<ApprovalStep>('check')
  const [currentAllowance, setCurrentAllowance] = useState<bigint>(0n)
  const [isLoading, setIsLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)

  // Check current allowance on mount
  useEffect(() => {
    if (!isOpen || !walletAddress) return

    const checkAllowance = async () => {
      setIsLoading(true)
      try {
        // Mock allowance check - in production, call contract
        // For now, assume no allowance
        setCurrentAllowance(0n)

        if (requiredAmount > 0n) {
          setStep('prompt')
        } else {
          setStep('complete')
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Failed to check allowance'
        setError(msg)
        setStep('error')
      } finally {
        setIsLoading(false)
      }
    }

    void checkAllowance()
  }, [isOpen, walletAddress, tokenAddress, requiredAmount])

  const handleApprove = async () => {
    setStep('signing')
    setError(null)

    try {
      // Mock approval - in production, call contract
      // This would build an approve() transaction and sign it
      await new Promise((resolve) => setTimeout(resolve, 1000))

      setStep('confirming')

      // Mock confirmation
      await new Promise((resolve) => setTimeout(resolve, 2000))

      setCurrentAllowance(requiredAmount * 2n) // Approve for 2x amount
      setStep('complete')
      toast.success(`Approved ${baseUnitsToAmount(requiredAmount, tokenDecimals)} ${tokenSymbol}`)

      setTimeout(() => {
        onApprovalComplete()
      }, 1000)
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Approval failed'
      setError(msg)
      setStep('error')
      toast.error(msg)
    }
  }

  const handleIncreaseAllowance = async () => {
    setStep('signing')
    setError(null)

    try {
      // Mock increase - in production, call increaseAllowance()
      await new Promise((resolve) => setTimeout(resolve, 1000))

      setStep('confirming')
      await new Promise((resolve) => setTimeout(resolve, 2000))

      setCurrentAllowance(requiredAmount * 2n)
      setStep('complete')
      toast.success('Allowance increased')

      setTimeout(() => {
        onApprovalComplete()
      }, 1000)
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to increase allowance'
      setError(msg)
      setStep('error')
      toast.error(msg)
    }
  }

  if (!isOpen) return null

  const needsApproval = currentAllowance < requiredAmount
  const isProcessing = ['signing', 'confirming'].includes(step)
  const displayCurrentAllowance = baseUnitsToAmount(currentAllowance, tokenDecimals)
  const displayRequiredAmount = baseUnitsToAmount(requiredAmount, tokenDecimals)

  return (
    <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4">
      <div className="bg-slate-900 rounded-xl border border-slate-700 max-w-md w-full shadow-2xl">
        {/* Header */}
        <div className="border-b border-slate-700 px-4 md:px-6 py-3 md:py-4 flex items-center gap-3">
          {step === 'complete' ? (
            <div className="w-6 h-6 md:w-8 md:h-8 rounded-full bg-green-500/20 border border-green-500/40 flex items-center justify-center flex-shrink-0">
              <span className="text-green-400 text-sm md:text-base">✓</span>
            </div>
          ) : isProcessing ? (
            <div className="w-6 h-6 md:w-8 md:h-8 rounded-full border-2 border-slate-500/30 border-t-stellar-400 animate-spin flex-shrink-0" />
          ) : (
            <div className="w-6 h-6 md:w-8 md:h-8 rounded-full bg-stellar-500/20 border border-stellar-500/40 flex items-center justify-center flex-shrink-0">
              <span className="text-stellar-400 text-sm md:text-base">🔑</span>
            </div>
          )}

          <div>
            <h3 className="text-base md:text-lg font-semibold">
              {step === 'complete' ? 'Approval Complete' : 'Token Approval'}
            </h3>
            <p className="text-xs md:text-sm text-slate-400">
              {isProcessing && step === 'signing' && 'Waiting for signature…'}
              {isProcessing && step === 'confirming' && 'Confirming on chain…'}
              {step === 'prompt' && needsApproval && 'Permission needed'}
              {step === 'prompt' && !needsApproval && 'Allowance sufficient'}
              {step === 'error' && 'Something went wrong'}
              {step === 'complete' && 'Ready to continue'}
            </p>
          </div>
        </div>

        {/* Body */}
        <div className="px-4 md:px-6 py-4 md:py-5 space-y-4">
          {/* Amount needed */}
          {step !== 'complete' && (
            <div className="bg-slate-800/60 rounded-lg p-3 md:p-4">
              <p className="text-xs text-slate-400 uppercase tracking-wide font-medium mb-2">
                Amount to approve
              </p>
              <p className="text-2xl md:text-3xl font-bold">
                {displayRequiredAmount}
                <span className="text-base md:text-lg ml-2 text-slate-400">{tokenSymbol}</span>
              </p>
              <p className="text-xs text-slate-500 mt-2">
                Token: {tokenAddress.slice(0, 6)}…{tokenAddress.slice(-6)}
              </p>
            </div>
          )}

          {/* Current allowance status */}
          {step === 'prompt' && (
            <div className={`rounded-lg p-3 md:p-4 border ${
              needsApproval
                ? 'bg-red-900/20 border-red-700/30'
                : 'bg-green-900/20 border-green-700/30'
            }`}>
              <p className="text-xs text-slate-400 mb-1">Current Allowance</p>
              <p className={`text-sm font-medium ${
                needsApproval ? 'text-red-400' : 'text-green-400'
              }`}>
                {displayCurrentAllowance === '0' ? 'None' : displayCurrentAllowance} {tokenSymbol}
              </p>

              {needsApproval && (
                <p className="text-xs text-red-400 mt-2">
                  You need to approve {displayRequiredAmount} {tokenSymbol} to proceed.
                </p>
              )}
            </div>
          )}

          {/* Error message */}
          {error && step === 'error' && (
            <div className="bg-red-900/20 border border-red-700/30 rounded-lg p-3 md:p-4">
              <p className="text-xs text-red-400">{error}</p>
            </div>
          )}

          {/* Info box */}
          {step === 'prompt' && (
            <div className="p-3 bg-slate-800/40 rounded text-xs text-slate-400 border border-slate-700/50">
              <p className="font-medium text-slate-300 mb-1">🔐 What is token approval?</p>
              <p>
                You're allowing the protocol to transfer up to {displayRequiredAmount} {tokenSymbol} on your behalf.
                This is a standard security practice that grants temporary permissions.
              </p>
            </div>
          )}

          {/* Complete message */}
          {step === 'complete' && (
            <div className="bg-green-900/20 border border-green-700/30 rounded-lg p-3 md:p-4 text-center">
              <p className="text-green-400 text-sm font-medium mb-2">✓ Approval successful</p>
              <p className="text-xs text-slate-400">
                You can now proceed with your transaction
              </p>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="border-t border-slate-700 px-4 md:px-6 py-3 md:py-4 flex gap-2 sm:gap-3">
          {step === 'complete' ? (
            <button
              type="button"
              onClick={onApprovalComplete}
              className="btn-primary w-full text-xs md:text-sm py-2 min-h-10"
            >
              Continue
            </button>
          ) : step === 'error' ? (
            <>
              <button
                type="button"
                onClick={() => setStep('prompt')}
                className="flex-1 btn-secondary text-xs md:text-sm py-2 min-h-10"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => handleApprove()}
                className="flex-1 btn-primary text-xs md:text-sm py-2 min-h-10"
              >
                Retry
              </button>
            </>
          ) : isProcessing ? (
            <button
              type="button"
              disabled
              className="btn-primary w-full text-xs md:text-sm py-2 min-h-10 opacity-50 cursor-not-allowed"
            >
              <span className="w-4 h-4 border-2 border-white/30 border-t-white rounded-full animate-spin inline-block mr-2" />
              {step === 'signing' ? 'Signing…' : 'Confirming…'}
            </button>
          ) : needsApproval ? (
            <>
              <button
                type="button"
                onClick={onApprovalComplete}
                className="flex-1 btn-secondary text-xs md:text-sm py-2 min-h-10"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => handleApprove()}
                className="flex-1 btn-primary text-xs md:text-sm py-2 min-h-10"
              >
                Approve
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={onApprovalComplete}
              className="btn-primary w-full text-xs md:text-sm py-2 min-h-10"
            >
              Continue
            </button>
          )}
        </div>
      </div>
    </div>
  )
}
