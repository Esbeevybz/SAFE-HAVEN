// ============================================================
//  Completion Step — onboarding summary and next steps
// ============================================================

import { useOnboarding } from '../../context/OnboardingContext'
import { useWallet } from '../../context/WalletContext'

export function OnboardingCompletion() {
  const { skipOnboarding, restartOnboarding, completionPercentage } = useOnboarding()
  const { wallet } = useWallet()

  return (
    <div className="space-y-6">
      {/* Success banner */}
      <div className="text-center space-y-3">
        <div className="inline-flex items-center justify-center w-20 h-20 rounded-full bg-gradient-to-br from-green-500/20 to-emerald-600/20 border border-green-500/30">
          <svg
            viewBox="0 0 24 24"
            fill="currentColor"
            className="w-10 h-10 text-green-400"
          >
            <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
          </svg>
        </div>
        <h2 className="text-2xl md:text-3xl font-bold text-white">
          You're All Set!
        </h2>
        <p className="text-slate-300 leading-relaxed">
          You've completed the SAFE-HAVEN onboarding and are ready to start using
          time-locked vaults.
        </p>
      </div>

      {/* Completion details */}
      <div className="space-y-3">
        <h3 className="font-semibold text-sm text-white uppercase tracking-wider">
          Covered Topics
        </h3>
        <div className="grid gap-2">
          {[
            'Welcome & Feature Overview',
            'Risk & Limitations',
            'Interactive Feature Tour',
            'Security Best Practices',
            ...(wallet ? ['Wallet Connection & Verification'] : []),
          ].map((topic, idx) => (
            <div
              key={idx}
              className="flex items-center gap-3 p-3 rounded-lg bg-slate-800/50 border border-slate-700/50"
            >
              <svg
                viewBox="0 0 24 24"
                fill="currentColor"
                className="w-5 h-5 text-green-400 flex-shrink-0"
              >
                <path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z" />
              </svg>
              <span className="text-sm text-slate-200">{topic}</span>
            </div>
          ))}
        </div>
      </div>

      {/* Quick start guide */}
      <div className="p-4 rounded-lg bg-gradient-to-r from-stellar-900/20 to-stellar-800/10 border border-stellar-700/30 space-y-3">
        <h3 className="font-semibold text-sm text-stellar-300 flex items-center gap-2">
          <svg viewBox="0 0 24 24" fill="currentColor" className="w-4 h-4">
            <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
          </svg>
          Your Next Steps
        </h3>
        <ol className="space-y-2 text-sm text-stellar-200/90">
          <li className="flex gap-3">
            <span className="font-semibold text-stellar-300 flex-shrink-0">1</span>
            <span>
              {wallet
                ? 'Go to Dashboard to review your current vaults'
                : 'Connect your Stellar wallet in the top-right corner'}
            </span>
          </li>
          <li className="flex gap-3">
            <span className="font-semibold text-stellar-300 flex-shrink-0">2</span>
            <span>
              Click "New Deposit" to create your first time-locked vault
            </span>
          </li>
          <li className="flex gap-3">
            <span className="font-semibold text-stellar-300 flex-shrink-0">3</span>
            <span>
              Set your lock period, interest parameters, and deposit amount
            </span>
          </li>
          <li className="flex gap-3">
            <span className="font-semibold text-stellar-300 flex-shrink-0">4</span>
            <span>
              Review the transaction and confirm in your wallet
            </span>
          </li>
          <li className="flex gap-3">
            <span className="font-semibold text-stellar-300 flex-shrink-0">5</span>
            <span>
              Monitor your vault in the Dashboard and track interest earnings
            </span>
          </li>
        </ol>
      </div>

      {/* Important reminders */}
      <div className="space-y-2">
        <h3 className="font-semibold text-sm text-white uppercase tracking-wider">
          Important Reminders
        </h3>
        <div className="space-y-2">
          <div className="p-3 rounded-lg bg-yellow-900/20 border border-yellow-700/30">
            <p className="text-xs text-yellow-200 font-semibold mb-1">⚠️ Security</p>
            <p className="text-xs text-yellow-200/90">
              Never share your seed phrase or private keys. Keep your wallet password secure.
            </p>
          </div>
          <div className="p-3 rounded-lg bg-orange-900/20 border border-orange-700/30">
            <p className="text-xs text-orange-200 font-semibold mb-1">📌 Lock Periods</p>
            <p className="text-xs text-orange-200/90">
              Once tokens are locked, early withdrawal incurs penalties. Choose wisely.
            </p>
          </div>
          <div className="p-3 rounded-lg bg-blue-900/20 border border-blue-700/30">
            <p className="text-xs text-blue-200 font-semibold mb-1">💡 Support</p>
            <p className="text-xs text-blue-200/90">
              Questions? Check the user guide or visit our documentation.
            </p>
          </div>
        </div>
      </div>

      {/* Resources */}
      <div className="space-y-2">
        <h3 className="font-semibold text-sm text-white uppercase tracking-wider">
          Helpful Resources
        </h3>
        <div className="grid gap-2">
          <a
            href="https://github.com/shortheartone/SAFE-HAVEN/blob/main/docs/USER_ONBOARDING.md"
            target="_blank"
            rel="noopener noreferrer"
            className="p-3 rounded-lg bg-slate-800/50 border border-slate-700/50 hover:border-stellar-500/50 transition-colors"
          >
            <p className="text-sm font-medium text-stellar-300 hover:text-stellar-200">
              User Guide →
            </p>
            <p className="text-xs text-slate-400">Detailed documentation and FAQs</p>
          </a>
          <a
            href="https://developers.stellar.org/docs/smart-contracts"
            target="_blank"
            rel="noopener noreferrer"
            className="p-3 rounded-lg bg-slate-800/50 border border-slate-700/50 hover:border-stellar-500/50 transition-colors"
          >
            <p className="text-sm font-medium text-stellar-300 hover:text-stellar-200">
              Stellar Docs →
            </p>
            <p className="text-xs text-slate-400">Learn more about Soroban smart contracts</p>
          </a>
          <a
            href="https://github.com/shortheartone/SAFE-HAVEN"
            target="_blank"
            rel="noopener noreferrer"
            className="p-3 rounded-lg bg-slate-800/50 border border-slate-700/50 hover:border-stellar-500/50 transition-colors"
          >
            <p className="text-sm font-medium text-stellar-300 hover:text-stellar-200">
              GitHub Repository →
            </p>
            <p className="text-xs text-slate-400">View source code and contribute</p>
          </a>
        </div>
      </div>

      {/* Progress summary */}
      <div className="text-center space-y-2 p-4 rounded-lg bg-slate-800/50 border border-slate-700/50">
        <div className="flex items-center justify-center gap-2">
          <div className="text-2xl font-bold text-stellar-400">{completionPercentage}%</div>
          <div>
            <p className="text-xs text-slate-400">Complete</p>
          </div>
        </div>
        <div className="w-full bg-slate-700/50 rounded-full h-1.5">
          <div
            className="bg-gradient-to-r from-stellar-500 to-stellar-400 h-1.5 rounded-full"
            style={{ width: '100%' }}
          />
        </div>
      </div>

      {/* Final actions */}
      <div className="flex gap-3 pt-4">
        <button onClick={restartOnboarding} className="btn-secondary flex-1">
          Restart Onboarding
        </button>
        <button onClick={skipOnboarding} className="btn-primary flex-1">
          Close & Start Using
        </button>
      </div>
    </div>
  )
}
