// ============================================================
//  Risk Disclosure Step — risk acknowledgment
// ============================================================

import { useState } from 'react'
import { useOnboarding } from '../../context/OnboardingContext'

export function OnboardingRiskDisclosure() {
  const { nextStep, completeStep, acknowledgeRisk, riskAcknowledged } = useOnboarding()
  const [localAcknowledged, setLocalAcknowledged] = useState(riskAcknowledged)

  const handleContinue = () => {
    if (localAcknowledged) {
      acknowledgeRisk()
      completeStep('risk-disclosure')
      nextStep()
    }
  }

  const handleCheckboxChange = () => {
    setLocalAcknowledged(!localAcknowledged)
  }

  return (
    <div className="space-y-6">
      {/* Warning icon */}
      <div className="flex justify-center">
        <div className="inline-flex items-center justify-center w-20 h-20 rounded-full bg-gradient-to-br from-yellow-500/20 to-orange-500/20 border border-yellow-500/30">
          <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth={2}
            className="w-10 h-10 text-yellow-400"
          >
            <path d="M12 2L2 20h20L12 2z" />
            <path d="M12 9v4M12 17h.01" />
          </svg>
        </div>
      </div>

      <div className="space-y-4">
        <h2 className="text-xl font-semibold text-white text-center">
          Important Risk Disclosures
        </h2>

        {/* Risk items */}
        <div className="space-y-3">
          <div className="p-4 rounded-lg bg-slate-800/50 border border-red-700/30">
            <h3 className="font-semibold text-red-300 mb-2 flex items-start gap-2">
              <span className="flex-shrink-0 w-5 h-5 rounded-full bg-red-500/20 flex items-center justify-center text-xs">1</span>
              Smart Contract Risk
            </h3>
            <p className="text-sm text-slate-300 ml-7">
              SAFE-HAVEN is a smart contract and may contain undiscovered vulnerabilities or bugs.
              Always audit code and understand the risks before depositing significant amounts.
            </p>
          </div>

          <div className="p-4 rounded-lg bg-slate-800/50 border border-red-700/30">
            <h3 className="font-semibold text-red-300 mb-2 flex items-start gap-2">
              <span className="flex-shrink-0 w-5 h-5 rounded-full bg-red-500/20 flex items-center justify-center text-xs">2</span>
              Wallet Security
            </h3>
            <p className="text-sm text-slate-300 ml-7">
              Your wallet security is your responsibility. Keep your seed phrase safe and never share
              it. Stolen credentials lead to permanent loss of funds.
            </p>
          </div>

          <div className="p-4 rounded-lg bg-slate-800/50 border border-red-700/30">
            <h3 className="font-semibold text-red-300 mb-2 flex items-start gap-2">
              <span className="flex-shrink-0 w-5 h-5 rounded-full bg-red-500/20 flex items-center justify-center text-xs">3</span>
              No Insurance
            </h3>
            <p className="text-sm text-slate-300 ml-7">
              Deposits in SAFE-HAVEN are not insured or protected by any entity. You assume all risk of loss.
            </p>
          </div>

          <div className="p-4 rounded-lg bg-slate-800/50 border border-red-700/30">
            <h3 className="font-semibold text-red-300 mb-2 flex items-start gap-2">
              <span className="flex-shrink-0 w-5 h-5 rounded-full bg-red-500/20 flex items-center justify-center text-xs">4</span>
              Irreversible Transactions
            </h3>
            <p className="text-sm text-slate-300 ml-7">
              Blockchain transactions cannot be reversed. Double-check all details before confirming
              deposits or withdrawals.
            </p>
          </div>

          <div className="p-4 rounded-lg bg-slate-800/50 border border-red-700/30">
            <h3 className="font-semibold text-red-300 mb-2 flex items-start gap-2">
              <span className="flex-shrink-0 w-5 h-5 rounded-full bg-red-500/20 flex items-center justify-center text-xs">5</span>
              Time-Lock Penalties
            </h3>
            <p className="text-sm text-slate-300 ml-7">
              Early withdrawal incurs penalties. Carefully consider your lock-up period before depositing.
            </p>
          </div>

          <div className="p-4 rounded-lg bg-slate-800/50 border border-red-700/30">
            <h3 className="font-semibold text-red-300 mb-2 flex items-start gap-2">
              <span className="flex-shrink-0 w-5 h-5 rounded-full bg-red-500/20 flex items-center justify-center text-xs">6</span>
              Market Risk
            </h3>
            <p className="text-sm text-slate-300 ml-7">
              Token values fluctuate. Time-locking does not protect against market downturns.
            </p>
          </div>
        </div>

        {/* Acknowledgment checkbox */}
        <div className="p-4 rounded-lg bg-gradient-to-r from-slate-800/70 to-slate-900/70 border border-slate-700/50">
          <label className="flex items-start gap-3 cursor-pointer">
            <input
              type="checkbox"
              checked={localAcknowledged}
              onChange={handleCheckboxChange}
              className="mt-1 w-5 h-5 rounded border-slate-600 bg-slate-900 cursor-pointer accent-stellar-500"
            />
            <span className="text-sm text-slate-200 leading-relaxed flex-1">
              I understand the risks and limitations of SAFE-HAVEN. I acknowledge that I am
              responsible for my wallet security and that all transactions are irreversible.
            </span>
          </label>
        </div>

        {/* Legal disclaimer */}
        <div className="text-xs text-slate-400 text-center leading-relaxed">
          <p>
            This is not financial advice. Do your own research and consult with professionals
            before making financial decisions.
          </p>
        </div>
      </div>

      {/* Actions */}
      <div className="flex gap-3 pt-4">
        <button disabled className="btn-secondary flex-1 opacity-50 cursor-not-allowed">
          Back
        </button>
        <button
          onClick={handleContinue}
          disabled={!localAcknowledged}
          className="btn-primary flex-1"
        >
          Continue
        </button>
      </div>
    </div>
  )
}
