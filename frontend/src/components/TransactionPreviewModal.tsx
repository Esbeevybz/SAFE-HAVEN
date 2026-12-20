import { useEffect, useState } from 'react'
import toast from 'react-hot-toast'
import { baseUnitsToAmount, formatBps } from '../lib/format'

export interface TransactionPreview {
  operation: 'deposit' | 'withdraw' | 'cancel'
  amount: bigint
  token: string
  tokenSymbol?: string
  estimatedGasStroops: number
  slippageBps: number
  unlockTime?: number
  penaltyBps?: number
  route?: {
    protocol: string
    fee: number
    impact: number
  }
}

interface TransactionPreviewModalProps {
  isOpen: boolean
  preview: TransactionPreview | null
  tokenDecimals: number
  xlmPrice?: number
  onConfirm: () => void
  onCancel: () => void
  isConfirming?: boolean
}

export function TransactionPreviewModal({
  isOpen,
  preview,
  tokenDecimals,
  xlmPrice = 0.15,
  onConfirm,
  onCancel,
  isConfirming = false,
}: TransactionPreviewModalProps) {
  const [expanded, setExpanded] = useState(false)

  if (!isOpen || !preview) return null

  const gasXlm = preview.estimatedGasStroops / 10_000_000
  const gasUsd = gasXlm * xlmPrice
  const amountDisplay = baseUnitsToAmount(preview.amount, tokenDecimals)
  const slippageAmount = preview.amount * BigInt(preview.slippageBps) / 10_000n
  const slippageDisplay = baseUnitsToAmount(slippageAmount, tokenDecimals)

  const getTotalCost = () => {
    if (preview.operation === 'deposit') {
      return preview.amount + BigInt(Math.ceil(gasXlm * 10_000_000))
    }
    return BigInt(Math.ceil(gasXlm * 10_000_000))
  }

  return (
    <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4">
      <div className="bg-slate-900 rounded-xl border border-slate-700 max-w-md w-full shadow-2xl">
        {/* Header */}
        <div className="border-b border-slate-700 px-4 md:px-6 py-3 md:py-4">
          <h3 className="text-base md:text-lg font-semibold">
            {preview.operation === 'deposit' && 'Review Deposit'}
            {preview.operation === 'withdraw' && 'Review Withdrawal'}
            {preview.operation === 'cancel' && 'Review Cancellation'}
          </h3>
          <p className="text-xs md:text-sm text-slate-400 mt-1">
            Confirm the details before proceeding
          </p>
        </div>

        {/* Body */}
        <div className="px-4 md:px-6 py-4 md:py-5 space-y-4">
          {/* Main Amount */}
          <div className="bg-slate-800/60 rounded-lg p-3 md:p-4">
            <p className="text-xs text-slate-400 uppercase tracking-wide font-medium mb-2">
              {preview.operation === 'deposit' ? 'Amount to Lock' : 'Amount to Receive'}
            </p>
            <p className="text-2xl md:text-3xl font-bold">
              {amountDisplay}
              <span className="text-base md:text-lg ml-2 text-slate-400">
                {preview.tokenSymbol || 'XLM'}
              </span>
            </p>
            {preview.route && (
              <p className="text-xs text-slate-500 mt-2">
                via {preview.route.protocol} • {preview.route.impact.toFixed(2)}% impact
              </p>
            )}
          </div>

          {/* Slippage */}
          <div className="grid grid-cols-2 gap-3">
            <div className="bg-slate-800/40 rounded-lg p-3">
              <p className="text-xs text-slate-500 mb-1">Slippage Tolerance</p>
              <p className="text-sm font-medium">{formatBps(preview.slippageBps)}</p>
              <p className="text-xs text-slate-500 mt-1">
                ≈ {slippageDisplay} {preview.tokenSymbol || 'XLM'}
              </p>
            </div>

            <div className="bg-slate-800/40 rounded-lg p-3">
              <p className="text-xs text-slate-500 mb-1">Est. Gas</p>
              <p className="text-sm font-medium">{gasXlm.toFixed(6)} XLM</p>
              <p className="text-xs text-slate-500 mt-1">≈ ${gasUsd.toFixed(4)}</p>
            </div>
          </div>

          {/* Lock Details (for deposit) */}
          {preview.operation === 'deposit' && preview.unlockTime && (
            <div className="bg-slate-800/40 rounded-lg p-3">
              <p className="text-xs text-slate-500 mb-2">Lock Details</p>
              <div className="space-y-1 text-xs">
                <div className="flex justify-between">
                  <span className="text-slate-400">Unlock Time</span>
                  <span className="text-slate-200">
                    {new Date(preview.unlockTime * 1000).toLocaleString()}
                  </span>
                </div>
                {preview.penaltyBps !== undefined && preview.penaltyBps > 0 && (
                  <div className="flex justify-between pt-1 border-t border-slate-700">
                    <span className="text-slate-400">Early Exit Penalty</span>
                    <span className="text-orange-400">{formatBps(preview.penaltyBps)}</span>
                  </div>
                )}
              </div>
            </div>
          )}

          {/* Advanced Details */}
          <button
            type="button"
            onClick={() => setExpanded(!expanded)}
            className="w-full text-xs font-medium text-slate-400 hover:text-slate-200 py-2 transition-colors"
          >
            {expanded ? '▼' : '▶'} Advanced Details
          </button>

          {expanded && (
            <div className="bg-slate-800/30 rounded-lg p-3 space-y-2 text-xs">
              <div className="flex justify-between">
                <span className="text-slate-400">Token</span>
                <span className="text-slate-200 font-mono">
                  {preview.token.slice(0, 6)}…{preview.token.slice(-6)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400">Gas (stroops)</span>
                <span className="text-slate-200 font-mono">{preview.estimatedGasStroops}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400">Decimal Precision</span>
                <span className="text-slate-200">{tokenDecimals} decimals</span>
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="border-t border-slate-700 px-4 md:px-6 py-3 md:py-4 flex gap-2 sm:gap-3">
          <button
            type="button"
            onClick={onCancel}
            disabled={isConfirming}
            className="flex-1 btn-secondary text-xs md:text-sm py-2 min-h-10"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={onConfirm}
            disabled={isConfirming}
            className="flex-1 btn-primary text-xs md:text-sm py-2 min-h-10"
          >
            {isConfirming ? (
              <span className="w-4 h-4 border-2 border-white/30 border-t-white rounded-full animate-spin" />
            ) : (
              'Confirm'
            )}
          </button>
        </div>
      </div>
    </div>
  )
}
