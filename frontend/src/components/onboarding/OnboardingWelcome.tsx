// ============================================================
//  Welcome Step — introduction and onboarding overview
// ============================================================

import { useOnboarding } from '../../context/OnboardingContext'

export function OnboardingWelcome() {
  const { nextStep, skipOnboarding, completeStep } = useOnboarding()

  const handleContinue = () => {
    completeStep('welcome')
    nextStep()
  }

  return (
    <div className="space-y-6">
      {/* Hero section */}
      <div className="text-center space-y-3">
        <div className="inline-flex items-center justify-center w-16 h-16 rounded-full bg-gradient-to-br from-stellar-500/20 to-stellar-600/20 border border-stellar-500/30">
          <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth={2}
            className="w-8 h-8 text-stellar-400"
          >
            <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
          </svg>
        </div>
        <h2 className="text-2xl md:text-3xl font-bold text-white">
          Welcome to SAFE-HAVEN
        </h2>
        <p className="text-slate-300 leading-relaxed max-w-sm mx-auto">
          A secure, time-locked vault for your tokens on Stellar Soroban with
          compound interest and recovery options.
        </p>
      </div>

      {/* Features preview */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
        <div className="p-4 rounded-lg bg-slate-800/50 border border-slate-700/50">
          <div className="flex items-start gap-3">
            <div className="text-stellar-400 flex-shrink-0 mt-0.5">
              <svg
                viewBox="0 0 24 24"
                fill="currentColor"
                className="w-5 h-5"
              >
                <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
              </svg>
            </div>
            <div>
              <h3 className="font-semibold text-sm text-white">Time-Locked Vaults</h3>
              <p className="text-xs text-slate-400 mt-0.5">
                Lock tokens until a specific date with early withdrawal penalties
              </p>
            </div>
          </div>
        </div>

        <div className="p-4 rounded-lg bg-slate-800/50 border border-slate-700/50">
          <div className="flex items-start gap-3">
            <div className="text-stellar-400 flex-shrink-0 mt-0.5">
              <svg
                viewBox="0 0 24 24"
                fill="currentColor"
                className="w-5 h-5"
              >
                <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
              </svg>
            </div>
            <div>
              <h3 className="font-semibold text-sm text-white">Compound Interest</h3>
              <p className="text-xs text-slate-400 mt-0.5">
                Earn interest that compounds automatically over time
              </p>
            </div>
          </div>
        </div>

        <div className="p-4 rounded-lg bg-slate-800/50 border border-slate-700/50">
          <div className="flex items-start gap-3">
            <div className="text-stellar-400 flex-shrink-0 mt-0.5">
              <svg
                viewBox="0 0 24 24"
                fill="currentColor"
                className="w-5 h-5"
              >
                <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
              </svg>
            </div>
            <div>
              <h3 className="font-semibold text-sm text-white">Recovery Contacts</h3>
              <p className="text-xs text-slate-400 mt-0.5">
                Set up recovery contacts for account protection
              </p>
            </div>
          </div>
        </div>

        <div className="p-4 rounded-lg bg-slate-800/50 border border-slate-700/50">
          <div className="flex items-start gap-3">
            <div className="text-stellar-400 flex-shrink-0 mt-0.5">
              <svg
                viewBox="0 0 24 24"
                fill="currentColor"
                className="w-5 h-5"
              >
                <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
              </svg>
            </div>
            <div>
              <h3 className="font-semibold text-sm text-white">Transparent Fees</h3>
              <p className="text-xs text-slate-400 mt-0.5">
                Clear fee structure with no hidden charges
              </p>
            </div>
          </div>
        </div>
      </div>

      {/* Information box */}
      <div className="p-4 rounded-lg bg-blue-900/20 border border-blue-700/30">
        <p className="text-sm text-blue-200 leading-relaxed">
          💡 This onboarding guide takes about 5-10 minutes and covers all essential
          features. You can restart it anytime from Settings.
        </p>
      </div>

      {/* Actions */}
      <div className="flex gap-3 pt-4">
        <button onClick={skipOnboarding} className="btn-secondary flex-1">
          Skip
        </button>
        <button onClick={handleContinue} className="btn-primary flex-1">
          Get Started
        </button>
      </div>
    </div>
  )
}
