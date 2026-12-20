// ============================================================
//  Feature Tour Step — interactive feature introductions
// ============================================================

import { useState } from 'react'
import { useOnboarding } from '../../context/OnboardingContext'

interface Feature {
  id: string
  title: string
  description: string
  icon: React.ReactNode
  details: string[]
}

const FEATURES: Feature[] = [
  {
    id: 'deposits',
    title: 'Create Deposits',
    description: 'Lock tokens in time-locked vaults',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-8 h-8"
      >
        <rect x="3" y="11" width="18" height="11" rx="2" ry="2" />
        <path d="M7 11V7a2 2 0 012-2h6a2 2 0 012 2v4" />
      </svg>
    ),
    details: [
      'Choose any token available on Stellar',
      'Set your desired lock period (days to years)',
      'Specify compound interest parameters',
      'Review fees and penalties upfront',
    ],
  },
  {
    id: 'dashboard',
    title: 'Dashboard',
    description: 'Monitor all your active vaults',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-8 h-8"
      >
        <line x1="12" y1="2" x2="12" y2="22" />
        <path d="M17 5H9.5a1.5 1.5 0 0 0-1.5 1.5v12a1.5 1.5 0 0 0 1.5 1.5H17" />
      </svg>
    ),
    details: [
      'View all active deposits at a glance',
      'Track time remaining until unlock',
      'Monitor accrued interest and earnings',
      'See current token values and balances',
    ],
  },
  {
    id: 'withdrawals',
    title: 'Withdrawals',
    description: 'Manage locked tokens and early exits',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-8 h-8"
      >
        <path d="M19 14l-7 7m0 0l-7-7m7 7V3" />
      </svg>
    ),
    details: [
      'Withdraw tokens after lock period expires',
      'Early withdrawal with penalty option',
      'Cancel deposits before confirmation',
      'View penalty calculations in real-time',
    ],
  },
  {
    id: 'yield',
    title: 'Yield Dashboard',
    description: 'Track compound interest earnings',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-8 h-8"
      >
        <path d="M12 2v20M2 12h20" />
        <circle cx="12" cy="12" r="10" />
      </svg>
    ),
    details: [
      'View detailed interest accrual history',
      'Analyze compound growth projections',
      'Compare yields across deposits',
      'Export earnings reports',
    ],
  },
  {
    id: 'settings',
    title: 'Recovery Contacts',
    description: 'Set up account protection',
    icon: (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        className="w-8 h-8"
      >
        <path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2" />
        <circle cx="12" cy="7" r="4" />
      </svg>
    ),
    details: [
      'Add recovery contacts (email or wallet)',
      'Enable account recovery options',
      'Manage 2FA authentication',
      'Review security settings',
    ],
  },
]

export function OnboardingFeatureTour() {
  const { nextStep, completeStep, goToStep } = useOnboarding()
  const [selectedFeature, setSelectedFeature] = useState<string>(FEATURES[0].id)

  const feature = FEATURES.find((f) => f.id === selectedFeature)!

  const handleNext = () => {
    completeStep('feature-tour')
    nextStep()
  }

  const handleSelectFeature = (id: string) => {
    setSelectedFeature(id)
  }

  return (
    <div className="space-y-6">
      <div className="space-y-2">
        <h2 className="text-xl font-semibold text-white">
          Explore Key Features
        </h2>
        <p className="text-sm text-slate-400">
          Click on each feature to learn how it works
        </p>
      </div>

      {/* Feature buttons */}
      <div className="grid grid-cols-2 md:grid-cols-3 gap-2">
        {FEATURES.map((f) => (
          <button
            key={f.id}
            onClick={() => handleSelectFeature(f.id)}
            className={`p-3 rounded-lg border-2 transition-all text-center ${
              selectedFeature === f.id
                ? 'bg-stellar-500/20 border-stellar-500 text-stellar-300'
                : 'bg-slate-800/50 border-slate-700/50 text-slate-300 hover:border-stellar-500/50'
            }`}
          >
            <div className="text-stellar-400 mb-1 flex justify-center">{f.icon}</div>
            <p className="text-xs font-medium line-clamp-2">{f.title}</p>
          </button>
        ))}
      </div>

      {/* Feature detail view */}
      <div className="p-6 rounded-lg bg-gradient-to-br from-slate-800/60 to-slate-900/60 border border-slate-700/50 space-y-4">
        <div className="flex items-start gap-4">
          <div className="text-stellar-400 flex-shrink-0 p-3 rounded-lg bg-stellar-500/10 border border-stellar-500/20">
            {feature.icon}
          </div>
          <div className="flex-1">
            <h3 className="text-lg font-semibold text-white">{feature.title}</h3>
            <p className="text-sm text-slate-300 mt-1">{feature.description}</p>
          </div>
        </div>

        {/* Details list */}
        <div className="space-y-2 pl-16">
          {feature.details.map((detail, idx) => (
            <div key={idx} className="flex items-start gap-2">
              <div className="text-stellar-400 flex-shrink-0 mt-1">
                <svg viewBox="0 0 24 24" fill="currentColor" className="w-4 h-4">
                  <path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z" />
                </svg>
              </div>
              <p className="text-sm text-slate-300">{detail}</p>
            </div>
          ))}
        </div>
      </div>

      {/* Quick tip */}
      <div className="p-4 rounded-lg bg-blue-900/20 border border-blue-700/30">
        <p className="text-sm text-blue-200">
          💡 <span className="font-semibold">Tip:</span> You can access all these features
          from the navigation tabs at the top of the application.
        </p>
      </div>

      {/* Actions */}
      <div className="flex gap-3 pt-4">
        <button onClick={() => goToStep('risk-disclosure')} className="btn-secondary flex-1">
          Back
        </button>
        <button onClick={handleNext} className="btn-primary flex-1">
          Continue
        </button>
      </div>
    </div>
  )
}
