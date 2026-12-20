# Onboarding System - Quick Start Guide

## For Users

### First Time Using SAFE-HAVEN?
1. The onboarding wizard appears automatically on first visit
2. Follow the 6 steps at your own pace
3. Each step takes 1-2 minutes
4. You can skip anytime (button in top-right corner)
5. After completion, you'll see next steps and resources

### The 6 Steps
1. **Welcome** - Meet SAFE-HAVEN and its features (1 min)
2. **Risk Disclosure** - Understand the risks (2 min, required)
3. **Feature Tour** - Explore key features interactively (2 min)
4. **Security Best Practices** - Learn how to stay safe (3 min)
5. **Wallet Verification** - Connect your wallet (1 min, optional)
6. **Completion** - Next steps and resources (1 min)

### Need Help?
- **Restart Onboarding:** Settings → "Restart Onboarding Guide"
- **User Guide:** See link in onboarding completion screen
- **GitHub:** Community support and discussions
- **Documentation:** Comprehensive docs in the app

---

## For Developers

### Installation

The onboarding system is already integrated. No additional installation needed.

### How It Works

```
User visits app
    ↓
OnboardingProvider initializes
    ↓
Check localStorage for 'safe-haven-onboarding-state'
    ↓
If new user → Show OnboardingWizard at 'welcome' step
If returning → Show OnboardingWizard at last incomplete step
If completed → Don't show wizard (unless restarted)
```

### File Structure

```
src/
├── context/
│   └── OnboardingContext.tsx          # State management
├── components/
│   ├── OnboardingWizard.tsx           # Main container
│   └── onboarding/
│       ├── OnboardingWelcome.tsx
│       ├── OnboardingRiskDisclosure.tsx
│       ├── OnboardingFeatureTour.tsx
│       ├── OnboardingSecurityGuide.tsx
│       ├── OnboardingWalletVerification.tsx
│       └── OnboardingCompletion.tsx
├── __tests__/
│   └── onboarding.test.ts             # Tests
└── App.tsx                             # Provider & wizard added
```

### Using the Hook

```typescript
import { useOnboarding } from '../context/OnboardingContext'

function MyComponent() {
  const {
    isOnboarding,           // boolean - should show wizard?
    currentStep,            // string - current step name
    completedSteps,         // Set<string> - completed steps
    riskAcknowledged,       // boolean - user accepted risks?
    walletVerified,         // boolean - wallet connected?
    completionPercentage,   // number - 0-100%
    nextStep,               // () => void
    skipOnboarding,         // () => void
    restartOnboarding,      // () => void
    acknowledgeRisk,        // () => void
    verifyWallet,           // () => void
    completeOnboarding,     // () => void
  } = useOnboarding()

  return <div>{currentStep}</div>
}
```

### Customizing Steps

Each step is a separate component. To modify a step:

```typescript
// 1. Open src/components/onboarding/OnboardingRiskDisclosure.tsx
// 2. Edit the content (risks, descriptions, etc.)
// 3. Styling uses Tailwind CSS - same classes as rest of app
// 4. Test changes with: npm run dev
```

### Adding a New Step

1. **Create component** (`src/components/onboarding/OnboardingNewStep.tsx`)
   ```typescript
   import { useOnboarding } from '../../context/OnboardingContext'

   export function OnboardingNewStep() {
     const { nextStep, completeStep, goToStep } = useOnboarding()

     return (
       <div className="space-y-6">
         {/* Your content */}
         <button onClick={() => {
           completeStep('new-step-id')
           nextStep()
         }}>
           Continue
         </button>
       </div>
     )
   }
   ```

2. **Add to context** (`src/context/OnboardingContext.tsx`)
   ```typescript
   export type OnboardingStep =
     | 'welcome'
     | 'risk-disclosure'
     | 'feature-tour'
     | 'security-best-practices'
     | 'wallet-verification'
     | 'new-step-id'  // ← Add here
     | 'completed'

   const STEP_ORDER: OnboardingStep[] = [
     'welcome',
     'risk-disclosure',
     'feature-tour',
     'security-best-practices',
     'wallet-verification',
     'new-step-id',  // ← Add here
     'completed',
   ]
   ```

3. **Add to wizard** (`src/components/OnboardingWizard.tsx`)
   ```typescript
   import { OnboardingNewStep } from './onboarding/OnboardingNewStep'

   export function OnboardingWizard() {
     // ...
     {currentStep === 'new-step-id' && <OnboardingNewStep />}
   }
   ```

### Storage

Onboarding state is stored in localStorage:

```javascript
// Key: 'safe-haven-onboarding-state'
// Value:
{
  "currentStep": "feature-tour",
  "completedSteps": ["welcome", "risk-disclosure"],
  "riskAcknowledged": true,
  "walletVerified": false,
  "skippedOnboarding": false,
  "completionDate": null
}
```

**To clear:**
```javascript
localStorage.removeItem('safe-haven-onboarding-state')
// Or use: useOnboarding().resetOnboarding()
```

### Testing

Run the test suite:
```bash
npm run test:watch -- onboarding.test.ts
```

Add tests for your changes:
```typescript
it('should do something', () => {
  // Your test
})
```

### Common Tasks

#### Change Risk Items
1. Edit `src/components/onboarding/OnboardingRiskDisclosure.tsx`
2. Update the array of risk items
3. Adjust count in tests if needed

#### Modify Feature Tour
1. Edit `src/components/onboarding/OnboardingFeatureTour.tsx`
2. Update the `FEATURES` array
3. Each feature needs: id, title, description, icon, details

#### Update Security Tips
1. Edit `src/components/onboarding/OnboardingSecurityGuide.tsx`
2. Update the `SECURITY_TIPS` array
3. Set priority level (critical/high/medium)

#### Disable Onboarding for All Users
```typescript
// In App.tsx, comment out:
// <OnboardingWizard />
```

#### Force Onboarding for Testing
```typescript
// In browser console:
localStorage.removeItem('safe-haven-onboarding-state')
location.reload()
```

### Performance Tips

1. **Lazy load step components** (optional optimization)
   ```typescript
   const OnboardingWelcome = lazy(() => 
     import('./onboarding/OnboardingWelcome')
   )
   ```

2. **Memoize components** (if many re-renders)
   ```typescript
   export const OnboardingWelcome = memo(function OnboardingWelcome() {
     // ...
   })
   ```

3. **Monitor localStorage size**
   ```javascript
   // In console
   JSON.stringify(localStorage).length // bytes
   ```

### Debugging

Enable debug logging (future enhancement):
```typescript
// Add to OnboardingContext
const DEBUG = true
if (DEBUG) console.log('Onboarding state:', state)
```

Check localStorage:
```javascript
// In browser console
JSON.parse(localStorage.getItem('safe-haven-onboarding-state'))
```

Monitor step changes:
```typescript
// Add to any step component
useEffect(() => {
  console.log('Entered step:', currentStep)
}, [currentStep])
```

### Styling Reference

All components use existing Tailwind classes:

```typescript
// Buttons
className="btn-primary"      // Blue button
className="btn-secondary"    // Gray button
className="btn-danger"       // Red button

// Cards
className="card"             // Dark card background

// Text
className="text-white"       // White text
className="text-slate-300"   // Gray text
className="text-stellar-400" // Stellar blue

// Spacing
className="space-y-6"        // Vertical spacing
className="gap-3"            // Horizontal spacing
```

### Mobile Testing

Test on mobile:
```bash
# Start dev server
npm run dev

# Access from phone
# http://<your-ip>:5173
```

Or use browser DevTools:
- Chrome: F12 → Toggle device toolbar (Ctrl+Shift+M)
- Firefox: F12 → Responsive Design Mode (Ctrl+Shift+M)

---

## Troubleshooting

### Wizard Not Showing
```javascript
// Check if already completed
const state = JSON.parse(localStorage.getItem('safe-haven-onboarding-state'))
console.log(state?.skippedOnboarding, state?.currentStep)

// Reset
localStorage.removeItem('safe-haven-onboarding-state')
```

### Step Not Advancing
```javascript
// Check context is working
// In component: const { currentStep } = useOnboarding()
// Should print current step in console
```

### localStorage Full
```javascript
// Clear old data
localStorage.clear()
// Or just onboarding
localStorage.removeItem('safe-haven-onboarding-state')
```

### Mobile Keyboard Covering Content
- Adjust modal max-height in `OnboardingWizard.tsx`
- Current: `max-h-[90vh]`

---

## Resources

- **Main Guide:** `ONBOARDING_GUIDE.md`
- **Checklist:** `ONBOARDING_IMPLEMENTATION_CHECKLIST.md`
- **Code:** `src/context/OnboardingContext.tsx`
- **Tests:** `src/__tests__/onboarding.test.ts`
- **GitHub:** Community discussions and issues

---

**Last Updated:** December 2024  
**Version:** 1.0  
**Status:** Production Ready
