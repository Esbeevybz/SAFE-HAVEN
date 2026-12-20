# Proposal Voting Interface - Implementation Guide

## Overview

The Proposal Voting Interface is a comprehensive governance system for SAFE-HAVEN that enables decentralized decision-making through proposal creation, discussion, and community voting.

## Features

### 1. **Proposal Management**
- **Create Proposals**: Admins can create new governance proposals with:
  - Title and detailed description
  - Links to code diffs (GitHub compare URLs)
  - Audit/security review URLs
  - Automatic status tracking (Review → Voting → Approved/Vetoed/Executed)

- **Proposal Statuses**:
  - `review`: Initial state, awaiting reviewer approval
  - `voting`: Active voting phase where community can cast votes
  - `approved`: Proposal has met approval threshold
  - `executed`: Proposal has been implemented
  - `vetoed`: Proposal has been rejected or vetoed

### 2. **Voting System**
- **Vote Types**:
  - **Approve**: Vote in favor of the proposal
  - **Reject**: Vote against the proposal
  - **Veto**: Admin-level rejection power

- **Vote Tracking**:
  - Per-proposal vote counts (approval, rejection, veto)
  - Vote percentages with visual progress bars
  - User voting history (track if user has already voted)
  - Prevents duplicate votes from same user

- **Voting UI**:
  - Side panel with real-time vote statistics
  - Vote buttons with transaction status feedback
  - Optional comments on votes
  - Visual indicators for proposal status

### 3. **Proposal Display**
- **Proposal Cards**:
  - Quick overview with title, description, and status
  - Vote distribution visualization
  - Links to audit/review materials
  - Created/approved timestamps
  - Click to view full details

- **Statistics Dashboard**:
  - Active proposals count
  - Approved proposals count
  - Total votes across all proposals

## File Structure

```
frontend/src/
├── pages/
│   └── ProposalVotingPage.tsx       # Main voting page component
├── components/
│   ├── ProposalCard.tsx              # Individual proposal display
│   ├── VotingPanel.tsx               # Voting interface and status
│   ├── CreateProposalModal.tsx        # Proposal creation form
│   └── ProposalStats.tsx              # Statistics dashboard
└── types.ts                           # Type definitions
```

## Component Architecture

### ProposalVotingPage
Main page component that orchestrates the voting interface.

**Props:**
```typescript
interface ProposalVotingPageProps {
  contractInfo: ContractInfo
}
```

**Features:**
- Loads and displays proposals list
- Manages selected proposal for voting
- Handles vote submission
- Shows statistics dashboard
- Restricted proposal creation to admin users

**State:**
- `proposals`: Array of all governance proposals
- `selectedProposal`: Currently selected proposal for voting
- `voteTxStatus`: Transaction status ('idle', 'signing', 'submitting', 'confirming', 'success', 'error')
- `voteTxHash`: Transaction hash on success
- `voteTxError`: Error message if voting fails
- `showCreateModal`: Controls modal visibility

### ProposalCard
Displays a single proposal in a card format with voting statistics.

**Props:**
```typescript
interface ProposalCardProps {
  proposal: Proposal
  isSelected: boolean
  onSelect: (proposal: Proposal) => void
  isVoting: boolean
}
```

**Features:**
- Shows proposal title, description, and proposer
- Displays status badge with color coding
- Renders vote distribution with progress bars
- Shows links to audit/review materials
- Timestamps for creation and approval
- Click to select for detailed voting

### VotingPanel
Right-side panel showing voting options and proposal details.

**Props:**
```typescript
interface VotingPanelProps {
  proposal: Proposal
  voteTxStatus: TxStatus
  voteTxHash?: string
  voteTxError?: string
  onVote: (proposal: Proposal, approve: boolean, comment?: string) => void
  userAddress?: string
}
```

**Features:**
- Vote approve/reject buttons
- Real-time vote statistics
- Transaction status feedback
- Optional comment submission
- Shows if user already voted
- Handles wallet connection checks
- Displays success/error messages

### CreateProposalModal
Modal dialog for admins to create new proposals.

**Props:**
```typescript
interface CreateProposalModalProps {
  onClose: () => void
  onProposalCreated: (proposal: Proposal) => void
  userAddress?: string
}
```

**Features:**
- Form validation for all required fields
- URL format validation
- Error messages per field
- Character count for description
- Transaction status feedback
- Closes on successful creation

### ProposalStats
Dashboard showing governance statistics.

**Features:**
- Active proposals count
- Approved proposals count
- Total votes across all proposals
- Color-coded stat cards
- Real-time updates

## Type Definitions

### Proposal
```typescript
interface Proposal {
  id: number
  title: string
  description: string
  proposer: string                      // Stellar address
  status: ProposalStatus                // 'review' | 'voting' | 'approved' | 'executed' | 'vetoed'
  approvalVotes: number
  rejectionVotes: number
  vetoVotes: number
  diffUrl: string                       // Link to code diff
  auditUrl: string                      // Link to audit/review
  reviewUrl: string                     // Link to reviewer's comments
  createdAt: number                     // Unix timestamp (seconds)
  approvedAt?: number                   // Unix timestamp when approved
  userVote?: boolean                    // true = approved, false = rejected, undefined = not voted
}
```

### Vote
```typescript
interface Vote {
  proposalId: number
  voter: string                         // Stellar address
  approve: boolean                      // true = approve, false = reject
  comment?: string                      // Optional comment
  timestamp: number                     // Unix timestamp (seconds)
}
```

## Integration Points

### Smart Contract Methods (To Be Implemented)
```typescript
// Create a new upgrade proposal
buildProposeUpgrade(
  proposer: Address,
  oldVersion: string,
  newVersion: string,
  diffUrl: string,
  auditUrl: string,
  wasmHash: BytesN<32>
): Result<u32, VaultError>

// Submit a vote on a proposal
buildVote(
  voter: Address,
  proposalId: u32,
  approve: boolean
): Result<(), VaultError>

// Get proposal details
getProposal(proposalId: u32): Option<Proposal>

// Get user's vote on a proposal
getUserVote(proposalId: u32, voter: Address): Option<bool>

// List all proposals (paginated)
getProposals(offset: u32, limit: u32): Page<Proposal>
```

## Usage Examples

### Viewing Proposals
1. Click the "Governance" tab in the main navigation
2. See list of all proposals with quick stats
3. Click a proposal card to view details and voting options
4. Scroll through vote statistics and links

### Voting on a Proposal
1. Select a proposal from the list
2. Review the proposal details, audit links, and current votes
3. Click "Vote Approve" or "Vote Reject"
4. Sign the transaction with your wallet
5. Wait for confirmation
6. See success message with transaction hash

### Creating a Proposal (Admin Only)
1. Click "Create Proposal" button (visible only to admins)
2. Fill in proposal details:
   - Title (required)
   - Description (required, max 500 chars)
   - Diff URL (required, must be valid URL)
   - Audit URL (required, must be valid URL)
3. Click "Create Proposal"
4. Sign the transaction
5. Proposal enters review phase

## Styling & UI

### Color Coding
- **Status Badges**:
  - Review: Amber
  - Voting: Blue
  - Approved: Green
  - Executed: Emerald
  - Vetoed: Red

- **Vote Indicators**:
  - Approve: Green (#22c55e)
  - Reject: Red (#ef4444)
  - Veto: Orange (#f97316)

- **Buttons**:
  - Primary (blue): Main actions
  - Secondary (gray): Cancel/alternative
  - Success (green): Approve votes
  - Danger (red): Reject votes

### Responsive Design
- Mobile: Single column, full-width proposal cards
- Tablet: 2 columns with right panel
- Desktop: 3 columns with sticky voting panel

## Error Handling

### Vote Submission Errors
- **UpgradeNotFound**: Proposal doesn't exist
- **UpgradeNotVoting**: Proposal is not in voting phase
- **UpgradeAlreadyVoted**: User has already voted on this proposal
- **FundsStillLocked**: User lacks voting privilege

### Proposal Creation Errors
- **UpgradeEvidenceRequired**: Missing audit or diff URLs
- **UpgradeReviewRequired**: Needs valid reviewer and audit
- **InvalidProposal**: Title or description invalid

## Future Enhancements

1. **Comment System**: Allow users to add comments on proposals
2. **Vote Delegation**: Enable token holders to delegate voting power
3. **Weighted Voting**: Support voting power based on stake/holdings
4. **Proposal Discussion**: Forum-style discussion threads
5. **Historical Archives**: View past proposals and voting records
6. **Governance Analytics**: Voting trends, participation rates
7. **Scheduled Execution**: Automatic proposal execution on approval
8. **Multi-sig Voting**: Require multiple signatures for sensitive proposals

## Security Considerations

1. **Vote Authenticity**: Votes must be signed by the voter's wallet
2. **Duplicate Prevention**: Contract enforces one vote per user per proposal
3. **Replay Protection**: Votes are proposal-specific and timestamped
4. **Admin Override**: Veto power for critical security issues
5. **Review Phase**: Prevents rushed voting on unreviewed proposals
6. **URL Validation**: Client-side and server-side URL validation
7. **XSS Prevention**: All URLs are validated and links open in new tabs with rel="noopener noreferrer"

## Testing

### Manual Testing Checklist
- [ ] Proposals load on page mount
- [ ] Proposal cards display correct vote percentages
- [ ] Can select a proposal to view details
- [ ] Vote buttons work and show correct status
- [ ] Approve vote works with transaction signature
- [ ] Reject vote works with transaction signature
- [ ] Already voted message shows after voting
- [ ] Create proposal modal works for admins
- [ ] Form validation catches missing fields
- [ ] URL validation rejects invalid URLs
- [ ] Transaction error handling displays properly
- [ ] Mobile responsive layout works
- [ ] Voting panel is sticky on desktop

### Unit Tests (To Be Added)
```typescript
describe('ProposalCard', () => {
  // Vote percentage calculation
  // Status color mapping
  // URL link generation
})

describe('VotingPanel', () => {
  // Vote submission flow
  // Error handling
  // Comment submission
})

describe('CreateProposalModal', () => {
  // Form validation
  // URL validation
  // Success/error messages
})
```

## Deployment Checklist

- [ ] All components TypeScript compile without errors
- [ ] Proposal voting page integrated into routing
- [ ] "Governance" tab visible in TabNav
- [ ] Contract methods implemented for proposal CRUD
- [ ] Vote submission endpoints working
- [ ] Error messages clear and helpful
- [ ] Mobile responsiveness tested
- [ ] Accessibility (a11y) reviewed
- [ ] Rate limiting implemented for voting
- [ ] Audit URLs properly validated
- [ ] Transaction gas estimates accurate

## Support & Troubleshooting

### "Proposal not found" Error
- Proposal ID may be incorrect
- Proposal may have been deleted
- Contract state may be out of sync
- Try refreshing the page

### "Already voted" Error
- Each user can only vote once per proposal
- Cannot change vote after submission
- Wait for proposal to move to next phase

### "Review required" Error
- Proposal must be reviewed before voting starts
- Admin reviewer must approve the proposal
- Check if audit/diff URLs are valid

## Related Documentation

- [Governance.md](./GOVERNANCE.md) - Governance overview
- [Contract.rs](./contracts/safe-haven/src/contract.rs) - Smart contract implementation
- [Contributing.md](./CONTRIBUTING.md) - Contribution guidelines
