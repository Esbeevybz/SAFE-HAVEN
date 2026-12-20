// ============================================================
//  Security Best Practices Step — security education
// ============================================================

import { useState } from 'react'
import { useOnboarding } from '../../context/OnboardingContext'

interface SecurityTip {
  id: string
  title: string
  description: string
  icon: React.ReactNode
  details: string[]
  priority: 'critical' | 'high' | 'medium'
}

const SECURITY_TIPS: SecurityTip[] = [
  {
    id: 'seed-phrase',
    title: 'Protect Your Seed Phrase',
    description: 'Your 12 or 24-word recovery phrase is the master key to your wallet',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-6 h-6"
      >
        <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
      </svg>
    ),
    priority: 'critical',
    details: [
      'Write it down on paper and store it securely',
      'Never share it via email, phone, or messaging apps',
      'Never enter it on websites or apps (except during wallet setup)',
      'Store multiple copies in separate secure locations',
    ],
  },
  {
    id: 'wallet-extension',
    title: 'Secure Your Wallet Extension',
    description: 'Your Freighter wallet extension is your interface to blockchain',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-6 h-6"
      >
        <rect x="3" y="11" width="18" height="11" rx="2" ry="2" />
        <path d="M7 11V7a2 2 0 012-2h6a2 2 0 012 2v4" />
      </svg>
    ),
    priority: 'critical',
    details: [
      'Use a strong, unique password for your wallet',
      'Keep your browser and extensions updated',
      'Never grant wallet access to unknown websites',
      'Review connected apps regularly and revoke unused access',
    ],
  },
  {
    id: 'transaction-verification',
    title: 'Always Verify Transactions',
    description: 'Double-check every transaction before confirming',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-6 h-6"
      >
        <circle cx="12" cy="12" r="10" />
        <path d="M12 16v-4M12 8h.01" />
      </svg>
    ),
    priority: 'critical',
    details: [
      'Verify recipient addresses match exactly',
      'Check the amount and token type',
      'Review fees and gas costs',
      'If something seems wrong, cancel and investigate',
    ],
  },
  {
    id: 'phishing-protection',
    title: 'Avoid Phishing Attacks',
    description: 'Scammers use fake websites and messages to steal credentials',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-6 h-6"
      >
        <path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z" />
      </svg>
    ),
    priority: 'high',
    details: [
      'Always use official URLs and bookmarks',
      'Verify domain names carefully',
      'Check for HTTPS and security indicators',
      'Never click links from emails or social media — navigate directly',
    ],
  },
  {
    id: 'two-factor',
    title: 'Enable Two-Factor Authentication',
    description: 'Add an extra security layer to critical accounts',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-6 h-6"
      >
        <rect x="3" y="11" width="18" height="11" rx="2" ry="2" />
        <path d="M7 11V7a2 2 0 012-2h6a2 2 0 012 2v4" />
      </svg>
    ),
    priority: 'high',
    details: [
      'Enable 2FA on email accounts associated with your wallet',
      'Use authenticator apps (Google Authenticator, Authy)',
      'Save backup codes in a secure location',
      'Consider hardware security keys for maximum protection',
    ],
  },
  {
    id: 'monitoring',
    title: 'Monitor Your Accounts',
    description: 'Regularly review activity and settings',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-6 h-6"
      >
        <circle cx="12" cy="12" r="1" />
        <path d="M19.07 4.93a10 10 0 0 0-14.14 0M2 12h20M12 2a10 10 0 0 1 10 10M12 22a10 10 0 0 1-10-10" />
      </svg>
    ),
    priority: 'medium',
    details: [
      'Check wallet transaction history regularly',
      'Review connected apps and permissions',
      'Monitor email for account activity alerts',
      'Set up alerts for large transactions',
    ],
  },
]

export function OnboardingSecurityGuide() {
  const { nextStep, completeStep, goToStep } = useOnboarding()
  const [selectedTip, setSelectedTip] = useState<string>(SECURITY_TIPS[0].id)

  const tip = SECURITY_TIPS.find((t) => t.id === selectedTip)!

  const handleNext = () => {
    completeStep('security-best-practices')
    nextStep()
  }

  const priorityColor = {
    critical: 'bg-red-900/20 border-red-700/30 text-red-300',
    high: 'bg-orange-900/20 border-orange-700/30 text-orange-300',
    medium: 'bg-yellow-900/20 border-yellow-700/30 text-yellow-300',
  }

  return (
    <div className="space-y-6">
      <div className="space-y-2">
        <h2 className="text-xl font-semibold text-white">
          Security Best Practices
        </h2>
        <p className="text-sm text-slate-400">
          Learn how to protect your wallet and assets
        </p>
      </div>

      {/* Security tips list */}
      <div className="space-y-2">
        {SECURITY_TIPS.map((t) => (
          <button
            key={t.id}
            onClick={() => setSelectedTip(t.id)}
            className={`w-full p-3 rounded-lg border-2 transition-all text-left ${
              selectedTip === t.id
                ? 'bg-stellar-500/20 border-stellar-500'
                : 'bg-slate-800/50 border-slate-700/50 hover:border-stellar-500/50'
            }`}
          >
            <div className="flex items-start gap-3">
              <div className="text-stellar-400 flex-shrink-0 mt-1">{t.icon}</div>
              <div className="flex-1 text-left">
                <h3 className="font-semibold text-sm text-white">{t.title}</h3>
                <p className="text-xs text-slate-400 mt-0.5">{t.description}</p>
              </div>
              {selectedTip === t.id && (
                <svg
                  viewBox="0 0 24 24"
                  fill="currentColor"
                  className="w-5 h-5 text-stellar-400 flex-shrink-0 mt-1"
                >
                  <path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z" />
                </svg>
              )}
            </div>
          </button>
        ))}
      </div>

      {/* Tip detail view */}
      <div className={`p-4 rounded-lg border ${priorityColor[tip.priority]}`}>
        <div className="flex items-start gap-3 mb-3">
          <div className="text-xl flex-shrink-0">{tip.icon}</div>
          <div className="flex-1">
            <h3 className="font-semibold text-sm">{tip.title}</h3>
            <p className="text-xs opacity-90 mt-0.5">{tip.description}</p>
          </div>
        </div>

        <div className="space-y-2 ml-9">
          {tip.details.map((detail, idx) => (
            <div key={idx} className="flex items-start gap-2">
              <div className="flex-shrink-0 mt-0.5 w-4 h-4 rounded-full border opacity-60 flex items-center justify-center text-xs" />
              <p className="text-xs opacity-90">{detail}</p>
            </div>
          ))}
        </div>
      </div>

      {/* Critical items callout */}
      <div className="p-4 rounded-lg bg-gradient-to-r from-red-900/20 to-red-900/10 border border-red-700/30">
        <p className="text-sm text-red-200 font-semibold mb-2">🔴 Critical:</p>
        <p className="text-xs text-red-200/90">
          Never share your seed phrase, private keys, or passwords with anyone, including
          SAFE-HAVEN support staff. We will never ask for sensitive information.
        </p>
      </div>

      {/* Actions */}
      <div className="flex gap-3 pt-4">
        <button onClick={() => goToStep('feature-tour')} className="btn-secondary flex-1">
          Back
        </button>
        <button onClick={handleNext} className="btn-primary flex-1">
          Continue
        </button>
      </div>
    </div>
  )
}
