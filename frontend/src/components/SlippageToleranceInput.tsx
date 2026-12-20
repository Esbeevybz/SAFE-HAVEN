import { useState, useEffect } from 'react'

interface SlippageToleranceInputProps {
  value: number
  onChange: (value: number) => void
  min?: number
  max?: number
  error?: string
  disabled?: boolean
}

export function SlippageToleranceInput({
  value,
  onChange,
  min = 0.1,
  max = 5,
  error,
  disabled = false,
}: SlippageToleranceInputProps) {
  const [input, setInput] = useState(value.toFixed(2))
  const [localError, setLocalError] = useState<string>('')

  useEffect(() => {
    setInput(value.toFixed(2))
  }, [value])

  const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const val = e.target.value
    setInput(val)

    const num = parseFloat(val)
    if (!val) {
      setLocalError('')
      return
    }

    if (isNaN(num)) {
      setLocalError('Must be a number')
      return
    }

    if (num < min) {
      setLocalError(`Minimum ${min}%`)
      return
    }

    if (num > max) {
      setLocalError(`Maximum ${max}%`)
      return
    }

    setLocalError('')
    onChange(num)
  }

  const handleQuickSet = (percent: number) => {
    setInput(percent.toFixed(2))
    setLocalError('')
    onChange(percent)
  }

  const displayError = localError || error

  return (
    <div>
      <div className="flex items-center justify-between mb-2">
        <label className="label text-xs">
          Slippage Tolerance
        </label>
        <div className="text-xs text-slate-400">
          Max loss: {baseUnitsToAmount(amount * BigInt(Math.round(value * 100)), decimals)} tokens
        </div>
      </div>

      <div className="flex gap-2 mb-3">
        {/* Quick select buttons */}
        {[0.1, 0.5, 1, 2].map((percent) => (
          <button
            key={percent}
            type="button"
            onClick={() => handleQuickSet(percent)}
            disabled={disabled}
            className={`px-3 py-1.5 rounded text-xs font-medium transition-colors ${
              parseFloat(input) === percent
                ? 'bg-stellar-600 text-white'
                : 'bg-slate-800 text-slate-300 hover:bg-slate-700 disabled:opacity-50'
            }`}
          >
            {percent}%
          </button>
        ))}
      </div>

      {/* Custom input */}
      <div className="relative">
        <input
          type="number"
          min={min}
          max={max}
          step="0.01"
          value={input}
          onChange={handleChange}
          disabled={disabled}
          placeholder="0.0"
          className={`input pr-8 ${displayError ? 'border-red-500 focus:ring-red-500/50 focus:border-red-500' : ''}`}
        />
        <span className="absolute right-3 top-1/2 -translate-y-1/2 text-slate-500 text-sm pointer-events-none">
          %
        </span>
      </div>

      {displayError && (
        <p className="text-xs text-red-400 mt-1">{displayError}</p>
      )}

      {/* Info box */}
      <div className="mt-2 p-2.5 bg-slate-800/40 rounded text-xs text-slate-400 border border-slate-700/50">
        <div className="flex items-start gap-2">
          <span className="text-slate-500 mt-0.5">ℹ️</span>
          <div>
            <p className="font-medium text-slate-300 mb-1">Slippage Protection</p>
            <p>
              Transaction will revert if output is less than expected. Lower values offer better protection
              but may cause transaction rejection during volatile markets.
            </p>
          </div>
        </div>
      </div>

      {/* Warning for high slippage */}
      {parseFloat(input) > 2 && (
        <div className="mt-2 p-2.5 bg-orange-900/20 rounded text-xs text-orange-400 border border-orange-700/30">
          ⚠️ High slippage tolerance increases risk of unfavorable execution.
        </div>
      )}

      {/* Warning for low slippage */}
      {parseFloat(input) < 0.2 && (
        <div className="mt-2 p-2.5 bg-blue-900/20 rounded text-xs text-blue-400 border border-blue-700/30">
          ℹ️ Very low slippage may cause transaction rejection during market volatility.
        </div>
      )}
    </div>
  )
}

// Helper: convert token amount to display format
function baseUnitsToAmount(baseUnits: bigint, decimals: number): string {
  const factor = 10n ** BigInt(decimals)
  const whole = baseUnits / factor
  const fraction = baseUnits % factor
  if (fraction === 0n) return whole.toString()
  const fractionStr = fraction.toString().padStart(decimals, '0')
  return `${whole}.${fractionStr}`.replace(/\.?0+$/, '')
}
