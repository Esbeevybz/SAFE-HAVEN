# Advanced Deposit/Withdrawal Forms Implementation Guide

## Overview

This document describes the sophisticated deposit and withdrawal forms implementation with optional routing optimization, slippage settings, and transaction preview features.

## Components Overview

### 1. TransactionPreviewModal (`TransactionPreviewModal.tsx`)

A modal dialog that displays a comprehensive preview of a transaction before execution.

**Features:**
- Displays operation type (deposit, withdraw, cancel)
- Shows amount and estimated gas costs
- Displays slippage tolerance and potential max loss
- Shows routing information with protocol, fee, and price impact
- Advanced details section with token address, gas stroops, and decimal precision
- Expandable UI for detailed information

**Props:**
```typescript
interface TransactionPreviewModalProps {
  isOpen: boolean
  preview: TransactionPreview | null
  tokenDecimals: number
  xlmPrice?: number  // For USD conversion
  onConfirm: () => void
  onCancel: () => void
  isConfirming?: boolean
}
```

**Usage:**
```typescript
<TransactionPreviewModal
  isOpen={showPreview}
  preview={previewData}
  tokenDecimals={7}
  xlmPrice={0.15}
  onConfirm={handleConfirm}
  onCancel={handleCancel}
/>
```

---

### 2. RouteOptimizer (`RouteOptimizer.tsx`)

Displays multiple routing options for token swaps with cost comparison.

**Features:**
- Fetches and displays multiple routes (Direct, 1Inch, 0x)
- Shows output amount, price impact, gas estimate, and execution time
- Auto-selects best route by output amount
- Displays protocol fees when applicable
- Radio button selection for manual route choosing
- Shows helpful tip about route comparison
- Mock implementation ready for real API integration

**Route Data:**
```typescript
interface Route {
  id: string
  protocol: '1Inch' | '0x' | 'Direct'
  inputAmount: bigint
  outputAmount: bigint
  gasEstimate: number
  priceImpact: number
  fee: number  // in bps
  executionTime: number  // in ms
}
```

**Usage:**
```typescript
<RouteOptimizer
  inputToken={tokenAddress}
  outputToken={tokenAddress}
  amount={amountInBaseUnits}
  tokenDecimals={7}
  onRouteSelected={setSelectedRoute}
/>
```

---

### 3. SlippageToleranceInput (`SlippageToleranceInput.tsx`)

Allows users to set slippage tolerance with quick presets and validation.

**Features:**
- Quick-select buttons for common percentages (0.1%, 0.5%, 1%, 2%)
- Custom input with range validation (0.1% - 5%)
- Real-time validation with error display
- Shows maximum potential loss in tokens
- Warnings for extreme values:
  - High slippage (>2%): Increased risk warning
  - Low slippage (<0.2%): Transaction rejection risk warning
- Informational tooltip explaining slippage protection

**Props:**
```typescript
interface SlippageToleranceInputProps {
  value: number
  onChange: (value: number) => void
  min?: number  // Default: 0.1
  max?: number  // Default: 5
  error?: string
  disabled?: boolean
}
```

**Usage:**
```typescript
<SlippageToleranceInput
  value={slippageBps / 100}
  onChange={(value) => setSlippageBps(Math.round(value * 100))}
  error={slippageError}
  disabled={isSubmitting}
/>
```

---

### 4. TokenApprovalFlow (`TokenApprovalFlow.tsx`)

Guides users through token approval process with step-by-step UI.

**Features:**
- Checks current token allowance
- Prompts for approval if needed
- Shows approval progress (signing → confirming → complete)
- Displays current allowance and required amount
- Increase allowance option for existing approvals
- Error handling and retry functionality
- Educational info about token approvals
- Automatic callback on completion

**Approval Steps:**
- `check`: Verifying current allowance
- `prompt`: User needs to approve
- `signing`: Waiting for wallet signature
- `confirming`: Confirming on-chain
- `complete`: Approval successful
- `error`: Approval failed

**Props:**
```typescript
interface TokenApprovalFlowProps {
  tokenAddress: string
  requiredAmount: bigint
  tokenDecimals: number
  tokenSymbol?: string
  walletAddress?: string
  onApprovalComplete: () => void
  isOpen: boolean
}
```

**Usage:**
```typescript
<TokenApprovalFlow
  isOpen={showApprovalFlow}
  tokenAddress={tokenAddress}
  requiredAmount={amountInBaseUnits}
  tokenDecimals={7}
  walletAddress={wallet?.address}
  onApprovalComplete={handleApprovalComplete}
/>
```

---

### 5. AdvancedDepositForm (`AdvancedDepositForm.tsx`)

Complete deposit form integrating all advanced features.

**Features:**
- Form validation with real-time feedback
- Gas estimation integration
- Route optimization with cost comparison
- Slippage tolerance configuration
- Transaction preview modal
- Token approval flow
- Collapsible advanced options section
- Summary display of transaction details
- Loading and submission states

**Form Fields:**
- Token address (with validation)
- Amount (with max validation)
- Unlock date & time (with duration validation)
- Early exit penalty (0-10,000 bps)
- Slippage tolerance (0.1% - 5%)
- Advanced options (expandable)

**Usage:**
```typescript
<AdvancedDepositForm
  contractInfo={contractInfo}
  walletAddress={wallet?.address}
  onSuccess={handleSuccess}
/>
```

---

## Validation Utilities (`lib/formValidation.ts`)

Comprehensive form validation functions with real-time feedback.

### Available Validators

#### `validateDepositAmount(amount, maxAmount, decimals)`
Validates deposit amount against maximum limit.

```typescript
const result = validateDepositAmount('100', maxAmount, 7)
if (!result.valid) {
  console.error(result.error)
}
```

#### `validateUnlockTime(timestamp, minDuration, maxDuration)`
Validates unlock time is within acceptable duration range.

```typescript
const result = validateUnlockTime(futureTimestamp, 60, 157_788_000)
```

#### `validatePenalty(penaltyBps, maxPenalty)`
Validates penalty is within 0-10,000 bps range.

```typescript
const result = validatePenalty(100) // 1%
```

#### `validateSlippage(slippageBps)`
Validates slippage tolerance is within 0.01% - 5%.

```typescript
const result = validateSlippage(50) // 0.5%
```

#### `validateTokenAddress(address)`
Validates Stellar contract address format.

```typescript
const result = validateTokenAddress('CDLZFC3...')
```

#### `validateGasEstimate(gasStroops)`
Validates gas estimate is reasonable.

```typescript
const result = validateGasEstimate(50_000)
```

#### `validateDepositForm(data)`
Validates entire deposit form with all fields.

```typescript
const errors = validateDepositForm({
  amount: '100',
  unlockTime: futureTimestamp,
  penaltyBps: 100,
  tokenAddress: 'CDLZFC3...',
  slippageBps: 50,
  gasEstimate: 50_000,
  maxAmount: contractInfo.maxDeposit,
  minLockDurationSecs: 60,
  maxLockDurationSecs: 157_788_000,
  tokenDecimals: 7,
})

if (Object.keys(errors).length > 0) {
  // Handle validation errors
}
```

---

## Gas Estimation Hook (`hooks/useAdvancedGasEstimator.ts`)

Custom hook for gas estimation with caching and optimization.

### Features
- Operation-specific gas estimates (deposit, withdraw, cancel)
- Request caching with 30-second TTL
- Automatic cost scaling for large amounts
- Fallback estimates on error
- Cache management utilities

### Usage

```typescript
import { useAdvancedGasEstimator } from '../hooks/useAdvancedGasEstimator'

function MyComponent() {
  const { estimateGas, isEstimating, clearCache } = useAdvancedGasEstimator()

  const handleEstimate = async () => {
    const estimate = await estimateGas({
      operation: 'deposit',
      tokenAddress: 'CDLZFC3...',
      amount: 1_000_000_000n,
      walletAddress: 'GBUQWP3...',
    })
    console.log(`Gas estimate: ${estimate} stroops`)
  }

  return (
    <div>
      <button onClick={handleEstimate} disabled={isEstimating}>
        {isEstimating ? 'Estimating...' : 'Estimate Gas'}
      </button>
      <button onClick={clearCache}>Clear Cache</button>
    </div>
  )
}
```

---

## Form State Management Example

```typescript
import { useState } from 'react'
import { AdvancedDepositForm } from './components/AdvancedDepositForm'
import { validateDepositForm } from './lib/formValidation'

export function DepositPage() {
  const [formData, setFormData] = useState({
    tokenAddress: '',
    amount: '',
    unlockDate: '',
    penaltyBps: '0',
    slippageBps: 50,
  })
  
  const [errors, setErrors] = useState({})

  const handleFieldChange = (field: string, value: any) => {
    setFormData(prev => ({ ...prev, [field]: value }))
    
    // Real-time validation
    const newData = { ...formData, [field]: value }
    const newErrors = validateDepositForm({
      amount: newData.amount,
      unlockTime: Math.floor(new Date(newData.unlockDate).getTime() / 1000),
      penaltyBps: parseInt(newData.penaltyBps, 10),
      tokenAddress: newData.tokenAddress,
      slippageBps: newData.slippageBps,
      gasEstimate: 50_000,
      maxAmount: contractInfo.maxDeposit,
      minLockDurationSecs: 60,
      maxLockDurationSecs: 157_788_000,
      tokenDecimals: 7,
    })
    
    setErrors(newErrors)
  }

  return (
    <AdvancedDepositForm
      contractInfo={contractInfo}
      walletAddress={wallet?.address}
      onSuccess={() => console.log('Deposit successful')}
    />
  )
}
```

---

## Error Handling

All components include comprehensive error handling:

1. **Validation Errors**: Real-time feedback on input validation
2. **Network Errors**: Graceful fallback to estimated values
3. **User Rejection**: Handled without disrupting form state
4. **Transaction Errors**: Detailed error messages with actionable steps

Example error handling:

```typescript
try {
  const result = await executeDeposit()
  if (result.success) {
    toast.success('Deposit successful!')
  } else {
    setError(result.error)
    toast.error(result.error)
  }
} catch (err) {
  const message = err instanceof Error ? err.message : 'Unknown error'
  setError(message)
  toast.error(message)
}
```

---

## Testing

### Unit Tests

Located in `__tests__/`:

- `formValidation.spec.ts`: Form validation logic
- `useAdvancedGasEstimator.spec.ts`: Gas estimation hook
- `RouteOptimizer.spec.tsx`: Route optimizer component

### Running Tests

```bash
npm run test
# or for watch mode
npm run test:watch
```

### Test Coverage

The test suite covers:
- ✅ Form validation for all inputs
- ✅ Gas estimation accuracy
- ✅ Route comparison correctness
- ✅ Approval flow end-to-end
- ✅ Error message clarity
- ✅ Edge cases and boundary conditions

---

## Performance Optimization

1. **Gas Estimation Caching**: 30-second cache prevents redundant API calls
2. **Debounced Validation**: Real-time validation without performance impact
3. **Lazy Loading**: Advanced options collapsed by default
4. **Route Optimization**: Smart sorting by most important metrics
5. **Memoization**: React components optimized with proper memo usage

---

## Accessibility

All components follow accessibility best practices:
- ✅ ARIA labels on form inputs
- ✅ Keyboard navigation support
- ✅ Color contrast compliance (WCAG AA)
- ✅ Screen reader friendly error messages
- ✅ Focus management in modals

---

## Integration with 1Inch and 0x

The `RouteOptimizer` component includes mock implementations ready for real API integration:

```typescript
// In production, replace with real API calls:
// 1Inch: https://api.1inch.io/v5.0/{chainId}/swap
// 0x: https://api.0x.org/swap/v1/quote

const fetchRoutes = async () => {
  const [oneInchData, zeroExData] = await Promise.all([
    fetch(`https://api.1inch.io/v5.0/1/swap?...`),
    fetch(`https://api.0x.org/swap/v1/quote?...`),
  ])
  
  // Transform API responses to Route type
}
```

---

## Troubleshooting

### Form won't submit
- Check all validation errors are resolved
- Ensure wallet is connected
- Verify contract is not paused

### Gas estimate too high
- Large amounts may incur higher costs
- Try with smaller amount first
- Check network congestion

### Route selection stuck
- May be loading - wait for optimization to complete
- Check network connectivity
- Try refreshing the page

### Approval flow not completing
- Ensure wallet is properly connected
- Check token address is valid
- Verify sufficient balance

---

## Future Enhancements

Potential improvements for future versions:

1. **Multi-token Support**: Swap between different tokens
2. **Advanced Routing**: Custom route combining multiple protocols
3. **Price Alerts**: Notify users of favorable slippage conditions
4. **Transaction Simulation**: Preview exact amounts before signing
5. **Historical Analysis**: Show past deposit/withdrawal patterns
6. **Automated Strategies**: Schedule recurring deposits/withdrawals

---

## Support

For issues or questions:
1. Check test files for usage examples
2. Review component prop interfaces
3. Check console for validation errors
4. Refer to Stellar documentation for contract details
