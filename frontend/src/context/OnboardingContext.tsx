// ============================================================
//  Onboarding Context — manages onboarding flow and state
// ============================================================

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
} from 'react'

export type OnboardingStep =
  | 'welcome'
  | 'risk-disclosure'
  | 'feature-tour'
  | 'security-best-practices'
  | 'wallet-verification'
  | 'completed'

export interface OnboardingState {
  currentStep: OnboardingStep
  completedSteps: Set<OnboardingStep>
  riskAcknowledged: boolean
  walletVerified: boolean
  skippedOnboarding: boolean
  completionDate: number | null
}

interface OnboardingContextValue {
  // --- state ---
  isOnboarding: boolean
  currentStep: OnboardingStep
  completedSteps: Set<OnboardingStep>
  riskAcknowledged: boolean
  walletVerified: boolean
  skippedOnboarding: boolean
  completionPercentage: number

  // --- actions ---
  startOnboarding: () => void
  completeStep: (step: OnboardingStep) => void
  goToStep: (step: OnboardingStep) => void
  nextStep: () => void
  skipOnboarding: () => void
  restartOnboarding: () => void
  acknowledgeRisk: () => void
  verifyWallet: () => void
  completeOnboarding: () => void

  // --- persistence ---
  resetOnboarding: () => void
}

const OnboardingContext = createContext<OnboardingContextValue | null>(null)

const STORAGE_KEY = 'safe-haven-onboarding-state'
const DEFAULT_STATE: OnboardingState = {
  currentStep: 'welcome',
  completedSteps: new Set(),
  riskAcknowledged: false,
  walletVerified: false,
  skippedOnboarding: false,
  completionDate: null,
}

const STEP_ORDER: OnboardingStep[] = [
  'welcome',
  'risk-disclosure',
  'feature-tour',
  'security-best-practices',
  'wallet-verification',
  'completed',
]

// ----------------------------------------------------------------
//  Provider
// ----------------------------------------------------------------

export function OnboardingProvider({ children }: { children: React.ReactNode }) {
  const [state, setState] = useState<OnboardingState>(DEFAULT_STATE)
  const [isLoading, setIsLoading] = useState(true)

  // Load state from localStorage on mount
  useEffect(() => {
    try {
      const stored = localStorage.getItem(STORAGE_KEY)
      if (stored) {
        const parsed = JSON.parse(stored)
        setState((prev) => ({
          ...prev,
          ...parsed,
          completedSteps: new Set(parsed.completedSteps || []),
        }))
      }
    } catch (error) {
      console.error('Failed to load onboarding state:', error)
    } finally {
      setIsLoading(false)
    }
  }, [])

  // Save state to localStorage whenever it changes
  const saveState = useCallback((newState: OnboardingState) => {
    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          ...newState,
          completedSteps: Array.from(newState.completedSteps),
        })
      )
    } catch (error) {
      console.error('Failed to save onboarding state:', error)
    }
  }, [])

  // ----------------------------------------------------------------
  //  Actions
  // ----------------------------------------------------------------

  const startOnboarding = useCallback(() => {
    const newState = {
      ...DEFAULT_STATE,
      currentStep: 'welcome' as OnboardingStep,
    }
    setState(newState)
    saveState(newState)
  }, [saveState])

  const completeStep = useCallback((step: OnboardingStep) => {
    setState((prev) => {
      const newState = {
        ...prev,
        completedSteps: new Set([...prev.completedSteps, step]),
      }
      saveState(newState)
      return newState
    })
  }, [saveState])

  const goToStep = useCallback((step: OnboardingStep) => {
    setState((prev) => {
      const newState = {
        ...prev,
        currentStep: step,
      }
      saveState(newState)
      return newState
    })
  }, [saveState])

  const nextStep = useCallback(() => {
    setState((prev) => {
      const currentIndex = STEP_ORDER.indexOf(prev.currentStep)
      const nextIndex = Math.min(currentIndex + 1, STEP_ORDER.length - 1)
      const nextStepValue = STEP_ORDER[nextIndex]

      const newState = {
        ...prev,
        currentStep: nextStepValue,
      }
      saveState(newState)
      return newState
    })
  }, [saveState])

  const skipOnboarding = useCallback(() => {
    setState((prev) => {
      const newState = {
        ...prev,
        skippedOnboarding: true,
        currentStep: 'completed' as OnboardingStep,
      }
      saveState(newState)
      return newState
    })
  }, [saveState])

  const restartOnboarding = useCallback(() => {
    startOnboarding()
  }, [startOnboarding])

  const acknowledgeRisk = useCallback(() => {
    setState((prev) => {
      const newState = {
        ...prev,
        riskAcknowledged: true,
      }
      saveState(newState)
      return newState
    })
  }, [saveState])

  const verifyWallet = useCallback(() => {
    setState((prev) => {
      const newState = {
        ...prev,
        walletVerified: true,
      }
      saveState(newState)
      return newState
    })
  }, [saveState])

  const completeOnboarding = useCallback(() => {
    setState((prev) => {
      const newCompletedSteps: Set<OnboardingStep> = new Set([
        ...prev.completedSteps,
        'completed' as OnboardingStep,
      ])
      const newState: OnboardingState = {
        ...prev,
        currentStep: 'completed',
        completedSteps: newCompletedSteps,
        completionDate: Date.now(),
      }
      saveState(newState)
      return newState
    })
  }, [saveState])

  const resetOnboarding = useCallback(() => {
    setState(DEFAULT_STATE)
    localStorage.removeItem(STORAGE_KEY)
  }, [])

  // Calculate completion percentage
  const completionPercentage = Math.round(
    (state.completedSteps.size / STEP_ORDER.length) * 100
  )

  // Determine if user should see onboarding
  const isOnboarding =
    !isLoading &&
    !state.skippedOnboarding &&
    state.currentStep !== 'completed' &&
    state.completedSteps.size < STEP_ORDER.length

  const contextValue: OnboardingContextValue = {
    isOnboarding,
    currentStep: state.currentStep,
    completedSteps: state.completedSteps,
    riskAcknowledged: state.riskAcknowledged,
    walletVerified: state.walletVerified,
    skippedOnboarding: state.skippedOnboarding,
    completionPercentage,
    startOnboarding,
    completeStep,
    goToStep,
    nextStep,
    skipOnboarding,
    restartOnboarding,
    acknowledgeRisk,
    verifyWallet,
    completeOnboarding,
    resetOnboarding,
  }

  return (
    <OnboardingContext.Provider value={contextValue}>
      {children}
    </OnboardingContext.Provider>
  )
}

// ----------------------------------------------------------------
//  Hook
// ----------------------------------------------------------------

export function useOnboarding() {
  const context = useContext(OnboardingContext)
  if (!context) {
    throw new Error('useOnboarding must be used within OnboardingProvider')
  }
  return context
}
