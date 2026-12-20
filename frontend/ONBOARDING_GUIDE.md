# SAFE-HAVEN Onboarding System

## Overview

The onboarding system provides a comprehensive, multi-step wizard that guides new users through SAFE-HAVEN features, risks, security best practices, and wallet connection. The system is designed to be mobile-friendly, accessible, and persistent across sessions.

## Architecture

### Context: `OnboardingContext`

Located in `src/context/OnboardingContext.tsx`

Manages the entire onboarding state and lifecycle:

```typescript
type OnboardingStep =
  | 'welcome'
  | 'risk-disclosure'
  | 'feature-tour'
  | 'security-best-practices'
  | 'wallet-verification'
  | 'completed'
```

**Key Features:**
- Persistent state using localStorage
- Step progression and navigation
- Risk acknowledgment tracking
- Wallet verification tracking
- Completion percentage calculation
- Skip and restart functionality

**Usage:**
```typescript
const { 
  isOnboarding,
  currentStep,
  completedSteps,
  riskAcknowledged,
  walletVerified,
  nextStep,
  skipOnboarding,
  restartOnboarding,
  acknowledgeRisk,
  verifyWallet,
} = useOnboarding()
```

### Components

#### Main Wizard: `OnboardingWizard`
- **Location:** `src/components/OnboardingWizard.tsx`
- **Purpose:** Main container that renders the appropriate step component
- **Features:**
  - Progress bar showing completion percentage
  - Skip button to exit onboarding
  - Responsive modal layout
  - Sticky header with progress indicator

#### Step Components

All step components are located in `src/components/onboarding/`:

1. **OnboardingWelcome**
   - Introduction and feature overview
   - Displays key features (Time-Locked Vaults, Compound Interest, Recovery, Fees)
   - Skip/Continue actions

2. **OnboardingRiskDisclosure**
   - 6 key risk items (Smart Contract, Wallet Security, No Insurance, etc.)
   - Mandatory checkbox acknowledgment
   - Legal disclaimer
   - Cannot proceed without acknowledgment

3. **OnboardingFeatureTour**
   - 5 interactive features with detailed descriptions
   - Click-to-select feature details
   - Each feature shows relevant details and use cases
   - Tips about navigation

4. **OnboardingSecurityGuide**
   - 6 security tips organized by priority
   - Critical items (Seed Phrase, Wallet Security, Transaction Verification)
   - High/Medium priority items
   - Critical warning box
   - Expandable detail sections

5. **OnboardingWalletVerification**
   - Wallet connection prompt
   - Displays connected wallet info
   - Supports multiple wallet types (Freighter, xBull, Albedo, etc.)
   - Network mismatch detection
   - Shows accessible features after connection

6. **OnboardingCompletion**
   - Completion summary with checkmarks
   - Covered topics recap
   - Quick start guide (5 steps)
   - Important reminders
   - Helpful resources (User Guide, Stellar Docs, GitHub)
   - Completion percentage display
   - Restart/Close options

## State Management

### Storage Key
```typescript
const STORAGE_KEY = 'safe-haven-onboarding-state'
```

### Persisted State
```typescript
interface OnboardingState {
  currentStep: OnboardingStep
  completedSteps: Set<OnboardingStep>
  riskAcknowledged: boolean
  walletVerified: boolean
  skippedOnboarding: boolean
  completionDate: number | null
}
```

## Integration

### 1. App Wrapper
Update `src/App.tsx` to include the provider and wizard:

```typescript
import { OnboardingProvider } from './context/OnboardingContext'
import { OnboardingWizard } from './components/OnboardingWizard'

export default function App() {
  return (
    <SecurityProvider>
      <NetworkProvider>
        <WalletProvider>
          <OnboardingProvider>
            <AppInner />
            <OnboardingWizard />
          </OnboardingProvider>
        </WalletProvider>
      </NetworkProvider>
    </SecurityProvider>
  )
}
```

### 2. Settings Page Integration
Users can restart onboarding from Settings:

```typescript
import { useOnboarding } from '../context/OnboardingContext'

export function SettingsPage() {
  const { restartOnboarding } = useOnboarding()

  return (
    <button onClick={() => restartOnboarding()}>
      Restart Onboarding Guide
    </button>
  )
}
```

## User Flows

### New User Flow
1. **Welcome** - Introduction and feature overview
2. **Risk Disclosure** - Required acknowledgment of risks
3. **Feature Tour** - Interactive exploration of features
4. **Security Best Practices** - Security education
5. **Wallet Verification** - Connect wallet (optional skip)
6. **Completion** - Summary and next steps

### Existing User Flow
- Onboarding persists to localStorage
- Returns to last incomplete step if restarted
- Can skip entire onboarding
- Can restart from Settings anytime

### Mobile User Flow
- Same steps as desktop
- Responsive modal that adapts to screen size
- Touch-friendly buttons and interactions
- Optimized for small screens with readable text

## Accessibility Features

- **Semantic HTML:** Proper heading levels, button roles, etc.
- **ARIA Labels:** Descriptive labels for icon buttons
- **Keyboard Navigation:** All interactive elements keyboard accessible
- **Color Contrast:** Text meets WCAG AA standards
- **Focus Indicators:** Clear focus states for keyboard users
- **Text Scale:** Readable fonts with proper sizing

## Completion Tracking

### Metrics
- Current step in the flow
- Set of completed steps
- Completion percentage (0-100%)
- Risk acknowledgment status
- Wallet verification status
- Skip status
- Completion date/timestamp

### Progress Display
- Progress bar shown at top of wizard
- Percentage displayed below bar
- Reflects all 6 steps

## Mobile Optimization

- **Responsive Layout:** Works on 320px+ screens
- **Touch Targets:** Minimum 44x44px buttons
- **Font Sizes:** Readable on mobile (14px minimum)
- **Modal Height:** Max 90vh to leave room for keyboard
- **Scrolling:** Content scrollable if exceeds viewport

## Testing

### Test File
Location: `src/__tests__/onboarding.test.ts`

### Test Coverage

**State Management:**
- ✅ Step progression
- ✅ Completion percentage calculation
- ✅ Risk acknowledgment tracking
- ✅ Wallet verification tracking
- ✅ Persistence to localStorage
- ✅ Corrupted data handling

**Navigation:**
- ✅ Step progression order
- ✅ Jump to specific steps
- ✅ Boundaries (can't go past end)
- ✅ Skip functionality
- ✅ Restart functionality

**UI Rendering:**
- ✅ Welcome step display
- ✅ Risk items count (6)
- ✅ Feature selection
- ✅ Security tips categorization
- ✅ Completion summary

**Mobile & Accessibility:**
- ✅ Responsive breakpoints
- ✅ ARIA labels present
- ✅ Keyboard navigation support
- ✅ Semantic HTML elements

### Running Tests
```bash
npm run test:watch -- onboarding.test.ts
```

## Best Practices

### For Users
1. **Read all risk disclosures carefully** - Especially the 6 key risks
2. **Follow the security guide** - Critical items can prevent fund loss
3. **Connect wallet when prompted** - Enables all features
4. **Review quick start guide** - Shows first steps after onboarding
5. **Access help anytime** - Settings page has restart button

### For Developers
1. **Don't skip the OnboardingProvider** - Essential for state management
2. **Don't modify step order** - Could break user expectations
3. **Test on mobile** - Critical for user experience
4. **Keep steps focused** - Each step should take 1-2 minutes
5. **Update progress bar** - User should see they're making progress

## Future Enhancements

### Planned Features
- [ ] Video/image content support (optional media per step)
- [ ] Multi-language support (i18n)
- [ ] Dynamic step skipping based on user preferences
- [ ] Analytics tracking (completion rates, drop-off points)
- [ ] A/B testing capability
- [ ] Tooltips for complex concepts
- [ ] Interactive demo transactions
- [ ] Keyboard shortcut hints

### Configuration Options
```typescript
// Future config could allow:
interface OnboardingConfig {
  enableSkip: boolean
  enableRestart: boolean
  requiredSteps: OnboardingStep[]
  skipAfterSeconds: number
  trackAnalytics: boolean
}
```

## Troubleshooting

### Onboarding Not Showing
- Check localStorage key: `safe-haven-onboarding-state`
- Verify OnboardingProvider wraps App
- Check browser console for errors
- Clear localStorage and refresh

### Progress Not Saving
- Check browser storage quota
- Verify localStorage is enabled
- Check for JSON serialization errors
- Try private/incognito mode to test

### Mobile Issues
- Zoom level affects viewport
- Test on actual devices, not just browser DevTools
- Check for keyboard covering content
- Test with different DPI settings

## Analytics Events (Future)

Potential analytics to track:

```typescript
// Step completion
analytics.track('onboarding_step_completed', { step, duration })

// Risk acknowledgment
analytics.track('onboarding_risk_acknowledged')

// Wallet verified
analytics.track('onboarding_wallet_verified', { walletType })

// Onboarding skipped
analytics.track('onboarding_skipped', { atStep })

// Onboarding completed
analytics.track('onboarding_completed', { totalDuration })

// Onboarding restarted
analytics.track('onboarding_restarted', { fromSettings: true })
```

## Security Considerations

### Data Stored
- No sensitive data stored in localStorage
- State is UI/flow only
- Risk acknowledgment timestamps
- Wallet verification status (not keys/addresses)

### GDPR Compliance
- Users can clear onboarding data anytime
- Reset available in Settings
- No third-party tracking (future feature)
- No personal data beyond UI state

## Support Resources

- **User Guide:** GitHub docs/USER_ONBOARDING.md
- **Security Guide:** GitHub docs/SECURITY.md
- **API Docs:** GitHub docs/API.md
- **FAQ:** GitHub docs/FAQ.md

## Version History

### v1.0 (Initial Release)
- 6-step onboarding wizard
- Risk disclosure and acknowledgment
- Feature tour
- Security best practices
- Wallet verification
- Mobile responsive
- Persistent state
- Restart capability from Settings

---

**Last Updated:** December 2024
**Maintained By:** SAFE-HAVEN Team
**License:** MIT
