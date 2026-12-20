import { useState, useEffect } from 'react'
import toast from 'react-hot-toast'
import { baseUnitsToAmount, amountToBaseUnits, formatBps, formatDuration } from '../lib/format'
import { TransactionPreviewModal, TransactionPreview } from './TransactionPreviewModal'
import { RouteOptimizer, Route } from './RouteOptimizer'
import { SlippageToleranceInput } from './SlippageToleranceInput'
import { TokenApprovalFlow } from './TokenApprovalFlow'
import type { ContractInfo } from '../App'

interface AdvancedDepositFormProps {
  contractInfo: ContractInfo
  walletAddress?: string
  onSuccess: () => void
}

export function AdvancedDepositForm({
  contractInfo,
  walletAddress,
  onSuccess,
}: AdvancedDepositFormProps) {
  // Form state
  const [tokenAddress, setTokenAddress] = useState('')
  const [amount, setAmount] = useState('')
  const [unlockDate, setUnlockDate] = useState('')
  const [penaltyBps, setPenaltyBps] = useState('0')
  const [slippageBps, setSlippageBps] = useState(50) // 0.5%
  const [tokenDecimals, setTokenDecimals] = useState(7)

  // Advanced features
  const [selectedRoute, setSelectedRoute] = useState<Route | null>(null)
  const [gasEstimate, setGasEstimate] = useState<number>(50000) // stroops
  const [showPreview, setShowPreview] = useState(false)
  const [showApprovalFlow, setShowApprovalFlow] = useState(false)

  // UI state
  const [isLoading, setIsLoading] = useState(false)
  const [isSubmitting, setIsSubmitting] = useState(false)
  const [expandAdvanced, setExpandAdvanced] = useState(false)

  // Computed values
  const amountNum = parseFloat(amount) || 0
  const penaltyBpsNum = parseInt(penaltyBps, 10) || 0
  const amountInBaseUnits = amount ? amountToBaseUnits(amount, tokenDecimals) : 0n
  const slippageAmount = amountInBaseUnits * BigInt(slippageBps) / 10_000n

  // Validation
  const errors = {
    amount: !amount ? '' :
      amountNum <= 0 ? 'Amount must be greater than 0' :
      amountInBaseUnits > contractInfo.maxDeposit ? `Max: ${baseUnitsToAmount(contractInfo.maxDeposit, tokenDecimals)}` : '',
    unlock: !unlockDate ? '' : 'Valid unlock date required',
    penalty: penaltyBpsNum < 0 || penaltyBpsNum > 10_000 ? 'Must be between 0 and 10,000' : '',
  }

  const isValid = !Object.values(errors).filter(Boolean).length &&
    amount && unlockDate && !contractInfo.paused

  const handleShowPreview = async () => {
    if (!isValid) return

    setShowPreview(true)
  }

  const handleConfirmPreview = async () => {
    setShowPreview(false)
    // Check if approval is needed (mock implementation)
    setShowApprovalFlow(true)
  }

  const handleApprovalComplete = async () => {
    setShowApprovalFlow(false)
    // Execute deposit
    setIsSubmitting(true)
    try {
      // Mock submission - in production, build and submit transaction
      await new Promise((resolve) => setTimeout(resolve, 2000))
      toast.success('Deposit successful!')
      setAmount('')
      setUnlockDate('')
      setPenaltyBps('0')
      onSuccess()
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Deposit failed'
      toast.error(msg)
    } finally {
      setIsSubmitting(false)
    }
  }

  const previewData: TransactionPreview = {
    operation: 'deposit',
    amount: amountInBaseUnits,
    token: tokenAddress,
    tokenSymbol: 'XLM',
    estimatedGasStroops: gasEstimate,
    slippageBps,
    unlockTime: Math.floor(new Date(unlockDate).getTime() / 1000),
    penaltyBps: penaltyBpsNum,
    route: selectedRoute ? {
      protocol: selectedRoute.protocol,
      fee: selectedRoute.fee,
      impact: selectedRoute.priceImpact,
    } : undefined,
  }

  return (
    <>
      {/* Modals */}
      <TransactionPreviewModal
        isOpen={showPreview}
        preview={previewData}
        tokenDecimals={tokenDecimals}
        onConfirm={handleConfirmPreview}
        onCancel={() => setShowPreview(false)}
        isConfirming={isSubmitting}
      />

      <TokenApprovalFlow
        isOpen={showApprovalFlow}
        tokenAddress={tokenAddress}
        requiredAmount={amountInBaseUnits}
        tokenDecimals={tokenDecimals}
        tokenSymbol="XLM"
        walletAddress={walletAddress}
        onApprovalComplete={handleApprovalComplete}
      />

      {/* Form */}
      <div className="card p-4 md:p-6">
        <h2 className="font-semibold text-base md:text-lg mb-1">Advanced Deposit</h2>
        <p className="text-xs md:text-sm text-slate-400 mb-4 md:mb-6">
          Lock tokens with routing optimization and advanced features
        </p>

        <form onSubmit={(e) => { e.preventDefault(); handleShowPreview() }} className="space-y-5">
          {/* Token Address */}
          <div>
            <label className="label">Token address</label>
            <input
              className="input"
              type="text"
              value={tokenAddress}
              onChange={(e) => setTokenAddress(e.target.value)}
              placeholder="CDLZFC3…"
              disabled={isSubmitting}
            />
          </div>

          {/* Amount */}
          <div>
            <label className="label">Amount</label>
            <div className="relative">
              <input
                className={`input pr-14 ${errors.amount ? 'border-red-500' : ''}`}
                type="number"
                min="0"
                step="0.000001"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                placeholder="0"
                disabled={isSubmitting}
              />
              <span className="absolute right-4 top-1/2 -translate-y-1/2 text-slate-500 text-sm pointer-events-none">
                XLM
              </span>
            </div>
            {errors.amount && <p className="text-xs text-red-400 mt-1">{errors.amount}</p>}
          </div>

          {/* Unlock Date */}
          <div>
            <label className="label">Unlock date & time</label>
            <input
              className={`input ${errors.unlock ? 'border-red-500' : ''}`}
              type="datetime-local"
              value={unlockDate}
              onChange={(e) => setUnlockDate(e.target.value)}
              disabled={isSubmitting}
            />
            {errors.unlock && <p className="text-xs text-red-400 mt-1">{errors.unlock}</p>}
          </div>

          {/* Penalty BPS */}
          <div>
            <label className="label">Early exit penalty (bps)</label>
            <div className="relative">
              <input
                className={`input pr-16 ${errors.penalty ? 'border-red-500' : ''}`}
                type="number"
                min="0"
                max="10000"
                value={penaltyBps}
                onChange={(e) => setPenaltyBps(e.target.value)}
                disabled={isSubmitting}
              />
              <span className="absolute right-4 top-1/2 -translate-y-1/2 text-slate-500 text-sm pointer-events-none">
                {formatBps(penaltyBpsNum)}
              </span>
            </div>
            {errors.penalty && <p className="text-xs text-red-400 mt-1">{errors.penalty}</p>}
          </div>

          {/* Route Optimizer */}
          {amount && tokenAddress && (
            <RouteOptimizer
              inputToken={tokenAddress}
              outputToken={tokenAddress}
              amount={amountInBaseUnits}
              tokenDecimals={tokenDecimals}
              onRouteSelected={setSelectedRoute}
            />
          )}

          {/* Advanced Options Toggle */}
          <button
            type="button"
            onClick={() => setExpandAdvanced(!expandAdvanced)}
            className="w-full text-left text-xs font-medium text-slate-400 hover:text-slate-200 py-2 transition-colors"
          >
            {expandAdvanced ? '▼' : '▶'} Advanced Options
          </button>

          {expandAdvanced && (
            <div className="bg-slate-800/40 rounded-lg p-4 space-y-4 border border-slate-700/50">
              {/* Slippage Tolerance */}
              <div>
                <label className="label text-xs mb-3">Slippage Tolerance</label>
                <div className="space-y-2">
                  <div className="flex gap-2">
                    {[0.1, 0.5, 1, 2].map((percent) => (
                      <button
                        key={percent}
                        type="button"
                        onClick={() => setSlippageBps(Math.round(percent * 100))}
                        className={`px-3 py-1.5 rounded text-xs font-medium transition-colors ${
                          slippageBps === Math.round(percent * 100)
                            ? 'bg-stellar-600 text-white'
                            : 'bg-slate-800 text-slate-300 hover:bg-slate-700'
                        }`}
                      >
                        {percent}%
                      </button>
                    ))}
                  </div>
                  <input
                    type="range"
                    min="1"
                    max="500"
                    value={slippageBps}
                    onChange={(e) => setSlippageBps(parseInt(e.target.value, 10))}
                    className="w-full"
                  />
                  <div className="flex justify-between text-xs text-slate-400">
                    <span>Tolerance: {(slippageBps / 100).toFixed(2)}%</span>
                    <span>Max loss: {baseUnitsToAmount(slippageAmount, tokenDecimals)} tokens</span>
                  </div>
                </div>
              </div>

              {/* Gas Estimate Display */}
              <div className="bg-slate-900/60 rounded p-3">
                <div className="flex justify-between items-center mb-2">
                  <span className="text-xs text-slate-400">Estimated Gas</span>
                  <span className="text-sm font-medium">
                    {(gasEstimate / 10_000_000).toFixed(6)} XLM
                  </span>
                </div>
                <div className="text-xs text-slate-500">
                  ≈ $
                  {((gasEstimate / 10_000_000) * 0.15).toFixed(4)}
                </div>
              </div>

              {/* Summary */}
              {amount && unlockDate && (
                <div className="bg-slate-900/60 rounded p-3 space-y-2 text-xs">
                  <p className="text-slate-400 font-medium mb-2">Summary</p>
                  <div className="flex justify-between">
                    <span className="text-slate-400">Total Cost</span>
                    <span className="text-slate-200">
                      {amount} XLM + gas
                    </span>
                  </div>
                  {penaltyBpsNum > 0 && (
                    <div className="flex justify-between pt-2 border-t border-slate-700">
                      <span className="text-slate-400">Early Exit Penalty</span>
                      <span className="text-orange-400">{formatBps(penaltyBpsNum)}</span>
                    </div>
                  )}
                </div>
              )}
            </div>
          )}

          {/* Submit Button */}
          <button
            type="submit"
            disabled={!isValid || isSubmitting}
            className="btn-primary w-full py-2.5 min-h-11"
          >
            {isSubmitting ? (
              <span className="w-4 h-4 border-2 border-white/30 border-t-white rounded-full animate-spin inline-block" />
            ) : (
              'Review & Lock Tokens'
            )}
          </button>
        </form>
      </div>
    </>
  )
}
