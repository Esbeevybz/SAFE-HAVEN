// ============================================================
//  Onboarding Wizard — multi-step onboarding flow
// ============================================================

import { useOnboarding } from '../context/OnboardingContext'
import { useWallet } from '../context/WalletContext'
import { OnboardingWelcome } from './onboarding/OnboardingWelcome'
import { OnboardingRiskDisclosure } from './onboarding/OnboardingRiskDisclosure'
import { OnboardingFeatureTour } from './onboarding/OnboardingFeatureTour'
import { OnboardingSecurityGuide } from './onboarding/OnboardingSecurityGuide'
import { OnboardingWalletVerification } from './onboarding/OnboardingWalletVerification'
import { OnboardingCompletion } from './onboarding/OnboardingCompletion'

export function OnboardingWizard() {
  const { isOnboarding, currentStep, completionPercentage, skipOnboarding } =
    useOnboarding()
  const { wallet } = useWallet()

  if (!isOnboarding) return null

  // Don't show onboarding if wallet isn't connected yet
  if (!wallet && currentStep !== 'welcome') return null

  return (
    <div className="fixed inset-0 bg-black/60 backdrop-blur-sm flex items-center justify-center z-50 p-4">
      <div className="bg-gradient-to-br from-slate-900 to-slate-800 rounded-2xl border border-slate-700/50 shadow-2xl max-w-2xl w-full max-h-[90vh] overflow-y-auto">
        {/* Header with progress */}
        <div className="sticky top-0 bg-gradient-to-r from-slate-900/95 to-slate-800/95 border-b border-slate-700/50 px-6 py-4 flex items-center justify-between gap-4">
          <div className="flex-1">
            <h1 className="text-lg md:text-xl font-semibold text-white">
              {currentStep === 'welcome' && 'Welcome to SAFE-HAVEN'}
              {currentStep === 'risk-disclosure' && 'Risk Acknowledgment'}
              {currentStep === 'feature-tour' && 'Feature Tour'}
              {currentStep === 'security-best-practices' && 'Security Best Practices'}
              {currentStep === 'wallet-verification' && 'Verify Your Wallet'}
              {currentStep === 'completed' && 'All Set!'}
            </h1>
            <div className="mt-2 w-full bg-slate-700/50 rounded-full h-1.5">
              <div
                className="bg-gradient-to-r from-stellar-500 to-stellar-400 h-1.5 rounded-full transition-all duration-300"
                style={{ width: `${completionPercentage}%` }}
              />
            </div>
            <p className="text-xs text-slate-400 mt-1">{completionPercentage}% complete</p>
          </div>

          {/* Skip button */}
          {currentStep !== 'completed' && (
            <button
              onClick={skipOnboarding}
              className="flex-shrink-0 text-slate-400 hover:text-slate-200 transition-colors"
              title="Skip onboarding"
              aria-label="Skip onboarding"
            >
              <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth={2}
                className="w-6 h-6"
              >
                <path d="M18 6L6 18M6 6l12 12" />
              </svg>
            </button>
          )}
        </div>

        {/* Content */}
        <div className="p-6 md:p-8">
          {currentStep === 'welcome' && <OnboardingWelcome />}
          {currentStep === 'risk-disclosure' && <OnboardingRiskDisclosure />}
          {currentStep === 'feature-tour' && <OnboardingFeatureTour />}
          {currentStep === 'security-best-practices' && <OnboardingSecurityGuide />}
          {currentStep === 'wallet-verification' && <OnboardingWalletVerification />}
          {currentStep === 'completed' && <OnboardingCompletion />}
        </div>
      </div>
    </div>
  )
}
