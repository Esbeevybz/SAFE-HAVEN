# Onboarding System - Visual & UI Reference

## Onboarding Flow Diagram

```
┌─────────────────────────────────────────────────────────────┐
│                   User Visits App                           │
└────────────────────┬────────────────────────────────────────┘
                     │
                     ▼
        ┌────────────────────────────┐
        │  Check localStorage for    │
        │  'onboarding-state'        │
        └────────────┬───────────────┘
                     │
        ┌────────────┴────────────┐
        │                         │
        ▼                         ▼
    ┌─────────┐           ┌──────────────┐
    │ New     │           │ Existing     │
    │ User    │           │ User         │
    └────┬────┘           └──────┬───────┘
         │                       │
         │            ┌──────────┴──────────┐
         │            │                     │
         ▼            ▼                     ▼
    ┌─────────┐  ┌──────────┐  ┌──────────────────┐
    │ Welcome │  │ Already  │  │ Restart From     │
    │ Step    │  │ Done     │  │ Settings (Opt)   │
    └────┬────┘  │ (Skip)   │  │                  │
         │       └──────────┘  └──────────────────┘
         │
         ▼
    ┌────────────────────────────────────────┐
    │  Risk Disclosure                       │
    │  (Required Acknowledgment)             │
    └────────┬───────────────────────────────┘
             │
             ▼
    ┌────────────────────────────────────────┐
    │  Feature Tour                          │
    │  (Deposits, Dashboard, Yield, etc)     │
    └────────┬───────────────────────────────┘
             │
             ▼
    ┌────────────────────────────────────────┐
    │  Security Best Practices               │
    │  (6 Tips with Priority Levels)         │
    └────────┬───────────────────────────────┘
             │
             ▼
    ┌────────────────────────────────────────┐
    │  Wallet Verification                   │
    │  (Optional - Can Skip)                 │
    └────────┬───────────────────────────────┘
             │
             ▼
    ┌────────────────────────────────────────┐
    │  Completion                            │
    │  (Next Steps & Resources)              │
    └────────┬───────────────────────────────┘
             │
             ▼
    ┌────────────────────────────────────────┐
    │  User Access to Main App               │
    │  (Can Restart Anytime from Settings)   │
    └────────────────────────────────────────┘
```

---

## Step-by-Step UI Mockups

### Step 1: Welcome
```
╔═══════════════════════════════════════════════════════════════╗
║                                                        ✕      ║
║  Welcome to SAFE-HAVEN                                        ║
║  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 17%        ║
║                                                                ║
║                        ✓ SAFE-HAVEN                           ║
║                                                                ║
║  A secure, time-locked vault for your tokens on Stellar      ║
║  Soroban with compound interest and recovery options.        ║
║                                                                ║
║  ✓ Time-Locked Vaults      ✓ Compound Interest              ║
║    Lock tokens until a       Earn interest that compounds    ║
║    specific date             automatically over time         ║
║                                                                ║
║  ✓ Recovery Contacts        ✓ Transparent Fees               ║
║    Set up recovery contacts   Clear fee structure with no     ║
║    for account protection    hidden charges                  ║
║                                                                ║
║  💡 This onboarding guide takes about 5-10 minutes and      ║
║     covers all essential features. You can restart it        ║
║     anytime from Settings.                                   ║
║                                                                ║
║           [Skip]  [Get Started]                              ║
╚═══════════════════════════════════════════════════════════════╝
```

### Step 2: Risk Disclosure
```
╔═══════════════════════════════════════════════════════════════╗
║                                                        ✕      ║
║  Risk Acknowledgment                                          ║
║  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 33%        ║
║                                                                ║
║                        ⚠ IMPORTANT                            ║
║                                                                ║
║  ① Smart Contract Risk                                       ║
║    SAFE-HAVEN is a smart contract and may contain           ║
║    undiscovered vulnerabilities or bugs.                    ║
║                                                                ║
║  ② Wallet Security                                          ║
║    Your wallet security is your responsibility. Keep your    ║
║    seed phrase safe and never share it.                     ║
║                                                                ║
║  ③ No Insurance                                              ║
║    Deposits in SAFE-HAVEN are not insured or protected by   ║
║    any entity. You assume all risk of loss.                 ║
║                                                                ║
║  ④ Irreversible Transactions                                 ║
║    Blockchain transactions cannot be reversed.              ║
║                                                                ║
║  ⑤ Time-Lock Penalties                                       ║
║    Early withdrawal incurs penalties. Carefully consider     ║
║    your lock-up period before depositing.                   ║
║                                                                ║
║  ⑥ Market Risk                                               ║
║    Token values fluctuate. Time-locking does not protect     ║
║    against market downturns.                                ║
║                                                                ║
║  ☐ I understand the risks and limitations of SAFE-HAVEN.    ║
║                                                                ║
║           [Back] [Continue]                                  ║
╚═══════════════════════════════════════════════════════════════╝
```

### Step 3: Feature Tour
```
╔═══════════════════════════════════════════════════════════════╗
║                                                        ✕      ║
║  Feature Tour                                                 ║
║  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 50%        ║
║                                                                ║
║  Explore Key Features                                        ║
║  Click on each feature to learn how it works               ║
║                                                                ║
║  [🗄️ Deposits]  [📊 Dashboard] [⬇️ Withdrawals]            ║
║  [💰 Yield]     [⚙️ Settings]                               ║
║                                                                ║
║  ╔══════════════════════════════════════════════════════╗   ║
║  ║ 🗄️  Create Deposits                                 ║   ║
║  ║ Lock tokens in time-locked vaults                   ║   ║
║  ╠══════════════════════════════════════════════════════╣   ║
║  ║ ✓ Choose any token available on Stellar             ║   ║
║  ║ ✓ Set your desired lock period (days to years)      ║   ║
║  ║ ✓ Specify compound interest parameters              ║   ║
║  ║ ✓ Review fees and penalties upfront                 ║   ║
║  ╚══════════════════════════════════════════════════════╝   ║
║                                                                ║
║  💡 You can access all these features from the navigation    ║
║     tabs at the top of the application.                     ║
║                                                                ║
║           [Back] [Continue]                                  ║
╚═══════════════════════════════════════════════════════════════╝
```

### Step 4: Security Best Practices
```
╔═══════════════════════════════════════════════════════════════╗
║                                                        ✕      ║
║  Security Best Practices                                      ║
║  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 67%        ║
║                                                                ║
║  🔒 Protect Your Seed Phrase (CRITICAL)                      ║
║  ☐ Your 12 or 24-word recovery phrase                        ║
║  ☐ Write it down on paper and store it securely              ║
║  ☐ Never share it via email, phone, or messaging             ║
║  ☐ Never enter it on websites or apps                        ║
║  ☐ Store multiple copies in separate secure locations        ║
║                                                                ║
║  🔐 Secure Your Wallet Extension (CRITICAL)                  ║
║  ☐ Use a strong, unique password for your wallet             ║
║  ☐ Keep your browser and extensions updated                  ║
║  ☐ Never grant wallet access to unknown websites             ║
║  ☐ Review connected apps regularly                           ║
║                                                                ║
║  ✅ Always Verify Transactions (CRITICAL)                    ║
║  ☐ Verify recipient addresses match exactly                  ║
║  ☐ Check the amount and token type                           ║
║  ☐ Review fees and gas costs                                 ║
║  ☐ If something seems wrong, cancel and investigate          ║
║                                                                ║
║  🚨 CRITICAL: Never share your seed phrase, private keys,    ║
║     or passwords with anyone, including SAFE-HAVEN support   ║
║     staff. We will never ask for sensitive information.      ║
║                                                                ║
║           [Back] [Continue]                                  ║
╚═══════════════════════════════════════════════════════════════╝
```

### Step 5: Wallet Verification
```
╔═══════════════════════════════════════════════════════════════╗
║                                                        ✕      ║
║  Verify Your Wallet                                           ║
║  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 83%        ║
║                                                                ║
║                        🔐 Connect Your Wallet                 ║
║                                                                ║
║  To use SAFE-HAVEN, connect a Stellar wallet. We recommend   ║
║  Freighter.                                                   ║
║                                                                ║
║  Supported Wallets:                                          ║
║  ✓ Freighter (recommended)                                   ║
║  ✓ xBull                                                     ║
║  ✓ Albedo                                                    ║
║  ✓ Lobstr                                                    ║
║  ✓ Hana                                                      ║
║                                                                ║
║  💡 Freighter is a browser extension that securely manages   ║
║     your Stellar wallet. Install it from the official store ║
║     for your browser.                                        ║
║                                                                ║
║           [Connect Wallet]                                   ║
║                                                                ║
║  Skip this step if you've already connected or want to       ║
║  explore first                                               ║
║  [Continue without connecting]                              ║
╚═══════════════════════════════════════════════════════════════╝
```

### Step 6: Completion
```
╔═══════════════════════════════════════════════════════════════╗
║                                                        ✕      ║
║  All Set!                                                     ║
║  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 100%       ║
║                                                                ║
║                        ✅ All Set!                            ║
║                                                                ║
║  You've completed the SAFE-HAVEN onboarding and are ready   ║
║  to start using time-locked vaults.                         ║
║                                                                ║
║  Covered Topics                                              ║
║  ✓ Welcome & Feature Overview                               ║
║  ✓ Risk & Limitations                                       ║
║  ✓ Interactive Feature Tour                                 ║
║  ✓ Security Best Practices                                  ║
║  ✓ Wallet Connection & Verification                         ║
║                                                                ║
║  Your Next Steps                                             ║
║  1. Go to Dashboard to review your current vaults            ║
║  2. Click "New Deposit" to create your first vault           ║
║  3. Set your lock period and deposit amount                  ║
║  4. Review the transaction and confirm in your wallet        ║
║  5. Monitor your vault and track interest earnings           ║
║                                                                ║
║  Helpful Resources                                           ║
║  [User Guide] [Stellar Docs] [GitHub Repository]            ║
║                                                                ║
║  100% Complete                                               ║
║  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 100%        ║
║                                                                ║
║           [Restart Onboarding] [Close & Start Using]         ║
╚═══════════════════════════════════════════════════════════════╝
```

---

## Component Hierarchy

```
App
├── OnboardingProvider (Context)
│   ├── AppInner
│   │   ├── Header
│   │   ├── TabNav
│   │   ├── Page Content (Dashboard, etc)
│   │   └── Footer
│   │
│   └── OnboardingWizard
│       ├── Header (Progress Bar)
│       ├── Skip Button
│       └── Content (One of):
│           ├── OnboardingWelcome
│           ├── OnboardingRiskDisclosure
│           ├── OnboardingFeatureTour
│           ├── OnboardingSecurityGuide
│           ├── OnboardingWalletVerification
│           └── OnboardingCompletion
```

---

## Color Scheme

| Element | Color | Hex | Usage |
|---------|-------|-----|-------|
| Primary Button | Stellar Blue | #0C8DE9 | CTA buttons |
| Secondary Button | Dark Gray | #1E293B | Secondary actions |
| Danger Button | Dark Red | #7F1D1D | Destructive actions |
| Background | Slate 950 | #030712 | Main bg |
| Card | Slate 900 | #0F172A | Card backgrounds |
| Border | Slate 700 | #334155 | Borders |
| Text Primary | Slate 100 | #F1F5F9 | Main text |
| Text Secondary | Slate 400 | #94A3B8 | Secondary text |
| Critical | Red | #EF4444 | Critical risks |
| High | Orange | #F97316 | High priority |
| Medium | Yellow | #EAB308 | Medium priority |

---

## Typography

| Element | Font Size | Weight | Line Height |
|---------|-----------|--------|-------------|
| Heading 1 | 2xl (28px) | Bold | 1.2 |
| Heading 2 | xl (20px) | Semibold | 1.3 |
| Heading 3 | lg (18px) | Semibold | 1.4 |
| Body | sm (14px) | Normal | 1.5 |
| Small | xs (12px) | Normal | 1.4 |
| Button | xs/sm (12-14px) | Medium | 1.2 |

---

## Spacing & Layout

```
Modal
├── Padding: 24px (6px on mobile)
├── Border Radius: 16px
├── Max Width: 42rem (672px)
├── Max Height: 90vh
└── Box Shadow: 2xl

Header
├── Padding: 16px 24px
├── Border: 1px solid
└── Background: Gradient

Progress Bar
├── Height: 6px
├── Border Radius: 9999px
└── Animation: Smooth

Buttons
├── Padding: 10px 20px
├── Border Radius: 8px
├── Min Height: 40px
└── Transition: All 200ms

Cards/Sections
├── Padding: 16px
├── Border: 1px solid
├── Border Radius: 12px
└── Background: Slate 800/50
```

---

## Interactive States

### Buttons
```
Default:  bg-stellar-600 text-white
Hover:    bg-stellar-500
Active:   bg-stellar-700
Disabled: opacity-50 cursor-not-allowed
Focus:    ring-2 ring-stellar-500/50
```

### Checkboxes
```
Unchecked: border-slate-600 bg-slate-900
Checked:   bg-stellar-500 border-stellar-500
Hover:     border-stellar-500/50
Focus:     ring-2 ring-stellar-500/50
Disabled:  opacity-50
```

### Inputs
```
Default:  bg-slate-800/60 border-slate-600
Focus:    bg-slate-800 border-stellar-500 ring-2
Error:    border-red-500
Disabled: opacity-50
```

---

## Responsive Design

### Breakpoints
- **Mobile:** < 640px
- **Tablet:** 640px - 1024px
- **Desktop:** > 1024px

### Adjustments by Screen
```
Mobile (320px-640px)
├── Padding: 16px
├── Font: Slightly smaller
├── Buttons: Full width
├── Modal: Edge-to-edge

Tablet (640px-1024px)
├── Padding: 20px
├── Font: Standard
├── Layout: 2 columns where applicable
├── Modal: Centered, medium

Desktop (1024px+)
├── Padding: 24px
├── Font: Standard
├── Layout: Multi-column
├── Modal: Centered, medium-large
```

---

## Accessibility Features

### Keyboard Navigation
- **Tab:** Move focus
- **Shift+Tab:** Move focus backward
- **Enter:** Activate button/submit
- **Space:** Toggle checkbox
- **Escape:** Close modal

### Screen Reader
- All buttons have aria-label
- Form inputs have associated labels
- Icon buttons have title attribute
- Semantic HTML structure
- Skip links where needed

### Visual
- Color contrast ratio > 4.5:1 (AA)
- Focus indicators visible
- Text scalable to 200%
- No color-only information
- Readable font sizes

---

## Loading States

### Progress Bar
```
Animated gradient moving left to right
Duration: 2s infinite
```

### Buttons
```
Default:  [CTA Text]
Loading:  [Spinner Icon] [Loading Text...]
Complete: [Check Icon] [Success!]
Error:    [Error Icon] [Retry]
```

---

## Error States

### Form Validation
```
❌ Empty field
   "This field is required"
   
❌ Invalid email
   "Please enter a valid email address"
   
❌ Risk not acknowledged
   "You must acknowledge the risks to continue"
   
❌ Wallet connection failed
   "Failed to connect wallet. Please try again."
```

---

## Animation Specifications

### Transitions
```
All: transition-all duration-300 ease-out
Colors: duration-200
Hover: duration-200
Focus: duration-100
```

### Keyframe Animations
```
pulse: opacity 2s ease-in-out
bounce: 1s ease-in-out
fade-in: 300ms ease-out
slide-up: 300ms ease-out
```

---

## Mobile Considerations

### Touch Targets
- Minimum 44x44px
- Padding: 12px minimum
- Spacing: 8px between targets

### Input Fields
- 56px minimum height
- Large enough for thumb
- Clear focus states

### Modals
- Full width on mobile (minus safe areas)
- Scrollable content
- Sticky header/footer
- Safe area padding (notch-aware)

---

## Dark Mode Support

All components use dark mode by default:
- Background: slate-950, slate-900
- Text: slate-100, slate-200
- Accents: stellar-400, stellar-500
- No light mode variant planned

---

## Print Styles

Not optimized for printing. Modal is hidden in print view.

---

## Browser Support

| Browser | Version | Support |
|---------|---------|---------|
| Chrome | 90+ | ✅ Full |
| Firefox | 88+ | ✅ Full |
| Safari | 14+ | ✅ Full |
| Edge | 90+ | ✅ Full |
| Mobile Safari | 14+ | ✅ Full |
| Chrome Mobile | 90+ | ✅ Full |

---

**Last Updated:** December 2024  
**Version:** 1.0  
**Status:** Complete
