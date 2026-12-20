# Proposal Voting Interface - Testing Guide

## Quick Start Testing

### Prerequisites
1. Node.js 16+ and npm installed
2. Frontend dependencies installed (`npm install`)
3. Browser with wallet extension (Freighter or similar)
4. Testnet/Mainnet access

### Local Development

```bash
cd /workspaces/SAFE-HAVEN/frontend

# Install dependencies
npm install

# Start dev server
npm run dev

# Type checking
npm run typecheck

# Run tests (if added)
npm run test:watch
```

## Component Testing Checklist

### ProposalVotingPage

#### Loading State
- [ ] Page shows loading spinner on initial load
- [ ] "Loading proposals..." message appears
- [ ] After 2-3 seconds, proposals appear or empty state shows

#### Empty State
- [ ] When no proposals exist, shows "No proposals yet" message
- [ ] Admin sees "Create Proposal" button
- [ ] Non-admin sees helpful message

#### Proposals Display
- [ ] Multiple proposals render correctly in grid layout
- [ ] Each proposal card shows title and description
- [ ] Status badges display correctly colored
- [ ] Vote percentages calculate correctly
- [ ] Mobile layout is single column
- [ ] Desktop layout is 2-3 columns with voting panel

#### Create Proposal (Admin Only)
- [ ] "Create Proposal" button only visible to admin
- [ ] Clicking button opens modal
- [ ] Modal closes on cancel
- [ ] Modal closes on successful creation
- [ ] New proposal appears at top of list

#### Error Handling
- [ ] Error state shows error message
- [ ] Can retry loading proposals
- [ ] Failed proposal creation shows error toast

---

### ProposalCard

#### Proposal Information
- [ ] Title displays correctly, truncated if too long
- [ ] Description shows first 2 lines, text truncated with ellipsis
- [ ] Proposer address shows in short format (G...)
- [ ] Status badge appears with correct color

#### Vote Display
- [ ] Approval votes progress bar green and accurate
- [ ] Rejection votes progress bar red and accurate
- [ ] Veto votes progress bar orange when applicable
- [ ] Vote counts display correctly (e.g., "12 votes")
- [ ] No progress bar width less than 2% (visual minimum)

#### Links
- [ ] Diff link opens in new tab
- [ ] Audit link opens in new tab
- [ ] Review link opens in new tab (if present)
- [ ] Links open with rel="noopener noreferrer"
- [ ] Multiple links display inline and wrap properly

#### Timestamps
- [ ] Created date shows "X days ago" format
- [ ] Approved date shows "MMM d, yyyy" format
- [ ] Both timestamps display correctly positioned

#### Interaction
- [ ] Card highlights when selected (blue border/background)
- [ ] Click selects card and updates voting panel
- [ ] Hover effect works on unselected cards
- [ ] Non-selected card shows hover state
- [ ] Voting state doesn't affect clickability

#### Responsive Design
- [ ] Card full width on mobile
- [ ] 2 columns on tablet
- [ ] 2-3 columns on desktop
- [ ] Text scales appropriately on all sizes
- [ ] Touch targets are at least 44px on mobile

---

### VotingPanel

#### Display
- [ ] Shows when proposal selected
- [ ] Sticky positioning on desktop (top: 20)
- [ ] Proposal details displayed correctly
- [ ] Vote distribution shows all vote types

#### Voting Buttons
- [ ] Approve button green and clickable
- [ ] Reject button red and clickable
- [ ] Buttons disabled while voting
- [ ] Buttons show loading state during submission
- [ ] Vote percentage updates after submission

#### Vote Submission Flow
- [ ] Click approve button opens signing dialog
- [ ] Transaction signs and submits
- [ ] Success message shows with tx hash
- [ ] tx hash links to explorer
- [ ] Vote buttons disappear after voting

#### Already Voted State
- [ ] "You have already voted" message appears
- [ ] Shows user's vote (Approve/Reject)
- [ ] Vote buttons hidden
- [ ] Can still see proposal details

#### Voting Closed State
- [ ] "Voting has ended" message shows
- [ ] Vote buttons hidden
- [ ] Appropriate message for outcome (approved/vetoed/executed)

#### Error Handling
- [ ] Network error shows error message
- [ ] Can retry voting
- [ ] Error clears when new proposal selected
- [ ] User can try different vote

#### Comments (Optional Feature)
- [ ] Comment checkbox toggles comment area
- [ ] Textarea appears when checked
- [ ] Comment is optional (can vote without)
- [ ] Comment text submitted with vote

#### Not Connected State
- [ ] Wallet not connected shows message
- [ ] Vote buttons disabled
- [ ] Instructions to connect wallet clear

---

### CreateProposalModal

#### Form Display
- [ ] Modal appears centered and focused
- [ ] Close button (X) in top right
- [ ] All required fields marked with *
- [ ] Form validation on input change

#### Title Field
- [ ] Accepts text input
- [ ] Shows error if empty on submit
- [ ] Error clears on edit

#### Description Field
- [ ] Textarea accepts multiline text
- [ ] Shows character count (e.g., "234/500")
- [ ] Shows error if empty on submit
- [ ] Error clears on edit

#### Diff URL Field
- [ ] Accepts URL input
- [ ] Shows error if empty on submit
- [ ] Shows error if invalid URL format
- [ ] Accepts valid GitHub URLs
- [ ] Error clears on edit

#### Audit URL Field
- [ ] Accepts URL input
- [ ] Shows error if empty on submit
- [ ] Shows error if invalid URL format
- [ ] Accepts various audit report URLs
- [ ] Error clears on edit

#### Form Validation
- [ ] All fields required (errors on empty)
- [ ] URL validation works for both URL fields
- [ ] Multiple errors show together
- [ ] Form submit disabled while validating

#### Submit Flow
- [ ] Submit button shows "Create Proposal" text
- [ ] Loading state shows spinner + "Creating..."
- [ ] Submit disabled during creation
- [ ] Success closes modal
- [ ] New proposal appears in list
- [ ] Success toast appears

#### Error Handling
- [ ] Submit error shows error message
- [ ] Can retry after error
- [ ] Error persists until user edits
- [ ] Form remains open for retry

#### Modal Interaction
- [ ] Clicking outside closes (if backdrop click enabled)
- [ ] Close button closes modal
- [ ] Cancel button closes modal
- [ ] ESC key closes modal

---

### ProposalStats

#### Display
- [ ] Three stat cards render
- [ ] Active proposals count correct
- [ ] Approved proposals count correct
- [ ] Total votes count correct
- [ ] Icons display for each stat
- [ ] Color coding matches theme

#### Responsive
- [ ] 1 column on mobile
- [ ] 3 columns on tablet/desktop
- [ ] Text scales appropriately

---

## Integration Testing

### Navigation
- [ ] "Governance" tab appears in TabNav
- [ ] Tab shows correct icon
- [ ] Can click to navigate to voting page
- [ ] Tab highlights when active
- [ ] Mobile menu includes Governance tab

### Admin Features
- [ ] Create Proposal button only visible to admin
- [ ] Admin checks passed correctly
- [ ] Non-admin cannot see create button

### Routing
- [ ] `setActiveTab('proposals')` navigates to page
- [ ] Page content loads correctly
- [ ] Other pages still work after visiting governance
- [ ] Refresh maintains proposals view

---

## User Flows - Full Testing

### Flow 1: View Proposals (Any User)
1. Navigate to Governance tab
2. Wait for proposals to load
3. See proposal list with stats
4. Click a proposal card
5. See voting panel update
6. Scroll to see all proposal details
7. Navigate to different proposal
8. Voting panel updates

**Expected Result**: Smooth navigation between proposals without errors

### Flow 2: Vote on Proposal (Connected User)
1. Navigate to Governance tab
2. Select a proposal in Voting status
3. See vote buttons active
4. Click Approve button
5. Sign transaction with wallet
6. See success message with tx hash
7. Click tx hash
8. Opens explorer in new tab
9. Try to click vote buttons again
10. See "Already voted" message

**Expected Result**: Vote submitted successfully, reflected in counts

### Flow 3: Create Proposal (Admin Only)
1. Connect as admin wallet
2. Navigate to Governance tab
3. See Create Proposal button
4. Click button
5. Modal opens
6. Fill in all fields:
   - Title: "Upgrade to v2.0"
   - Description: "Major security improvements"
   - Diff URL: "https://github.com/..."
   - Audit URL: "https://github.com/..."
7. Click Create Proposal
8. Sign transaction
9. See success toast
10. Modal closes
11. New proposal appears in list with "review" status

**Expected Result**: Proposal created and visible in list

### Flow 4: Error Handling - Invalid Input
1. Navigate to Governance tab
2. Click Create Proposal
3. Try to submit empty form
4. See validation errors
5. Fill some fields
6. Submit with invalid URL
7. See URL error message
8. Fix URL
9. Try again
10. Success

**Expected Result**: Form validation works as expected

### Flow 5: Mobile Responsive
1. Open in browser dev tools
2. Set to mobile viewport (375px)
3. Navigate to Governance
4. Proposals show in single column
5. Try to vote (if responsive modals)
6. Modal adapts to mobile
7. Can interact with all elements

**Expected Result**: Fully functional on mobile

---

## Performance Testing

### Load Testing
- [ ] Page loads proposals in < 2 seconds
- [ ] No visible lag when selecting proposals
- [ ] Vote submission responds quickly
- [ ] No memory leaks after repeated voting
- [ ] No duplicate requests when refreshing

### Browser DevTools
1. Open Network tab
2. Load Governance page
3. Check request count
4. Verify no failed requests
5. Check bundle size
6. Verify no console errors

---

## Accessibility Testing

### Keyboard Navigation
- [ ] Tab through buttons and inputs
- [ ] Enter submits forms
- [ ] ESC closes modals
- [ ] All interactive elements reachable by keyboard

### Screen Reader
- [ ] Labels associated with form inputs
- [ ] Button purposes clear
- [ ] Status badges have alt text
- [ ] Progress bars have aria-labels

### Color Contrast
- [ ] Text readable on all backgrounds
- [ ] Vote indicators distinguishable by pattern (not just color)
- [ ] Status badges readable

---

## Browser Compatibility

Test on:
- [ ] Chrome/Edge (latest)
- [ ] Firefox (latest)
- [ ] Safari (latest)
- [ ] Mobile Safari (iOS)
- [ ] Chrome Mobile (Android)

---

## Smart Contract Integration Tests

### Prerequisites
- [ ] Contract methods implemented and deployed
- [ ] Network connected to testnet/mainnet

### Tests

#### Get Proposals
```typescript
// Should return list of proposals
const proposals = await getProposals(0, 10)
expect(proposals.length).toBeGreaterThanOrEqual(0)
```

#### Create Proposal
```typescript
// Admin should be able to create
const id = await proposeUpgrade(
  admin,
  "v1.0",
  "v2.0",
  "https://github.com/diff",
  "https://github.com/audit"
)
expect(id).toBeGreaterThan(0)
```

#### Vote
```typescript
// User should be able to vote
const result = await voteUpgrade(voter, proposalId, true)
expect(result.success).toBe(true)
```

#### Duplicate Vote Check
```typescript
// Should prevent duplicate votes
await voteUpgrade(voter, proposalId, true)
expect(async () => {
  await voteUpgrade(voter, proposalId, false)
}).rejects.toThrow('AlreadyVoted')
```

---

## Manual Regression Tests

After each update, verify:
- [ ] Dashboard still works
- [ ] Deposit page works
- [ ] Withdraw page works
- [ ] Governance voting still works
- [ ] Admin panel unchanged
- [ ] No console errors

---

## Test Data

### Mock Proposals (for development)
```typescript
const mockProposals: Proposal[] = [
  {
    id: 1,
    title: "Upgrade to v2.0",
    description: "Major security improvements and performance enhancements",
    proposer: "GBRPYHIL2CI3FIQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H",
    status: "voting",
    approvalVotes: 15,
    rejectionVotes: 3,
    vetoVotes: 0,
    diffUrl: "https://github.com/example/compare/v1.0...v2.0",
    auditUrl: "https://github.com/example/security-audit-v2.0",
    reviewUrl: "https://github.com/example/review-v2.0",
    createdAt: Math.floor(Date.now() / 1000) - 86400,
    userVote: undefined,
  },
  // ... more proposals
]
```

---

## Documentation Tests

Verify all documentation is accurate:
- [ ] README matches implementation
- [ ] API docs reflect current contract state
- [ ] Type definitions match code
- [ ] Examples in docs work
- [ ] Links in docs are valid

---

## Sign-Off Checklist

Before marking complete:
- [ ] All unit tests passing
- [ ] All integration tests passing
- [ ] Manual testing complete
- [ ] Mobile responsiveness verified
- [ ] Accessibility tested
- [ ] Performance acceptable
- [ ] Browser compatibility verified
- [ ] Documentation complete and accurate
- [ ] No console errors or warnings
- [ ] Code review completed
- [ ] Ready for deployment
