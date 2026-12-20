import { formatDistanceToNow, format } from 'date-fns'
import { shortAddr } from '../lib/format'
import type { Proposal } from '../types'

interface ProposalCardProps {
  proposal: Proposal
  isSelected: boolean
  onSelect: (proposal: Proposal) => void
  isVoting: boolean
}

export function ProposalCard({
  proposal,
  isSelected,
  onSelect,
  isVoting,
}: ProposalCardProps) {
  const totalVotes = proposal.approvalVotes + proposal.rejectionVotes + proposal.vetoVotes
  const approvalPercent = totalVotes > 0 ? (proposal.approvalVotes / totalVotes) * 100 : 0
  const rejectionPercent = totalVotes > 0 ? (proposal.rejectionVotes / totalVotes) * 100 : 0
  const vetoPercent = totalVotes > 0 ? (proposal.vetoVotes / totalVotes) * 100 : 0

  const getStatusColor = (status: string) => {
    switch (status) {
      case 'review':
        return 'bg-amber-900/40 text-amber-300 border-amber-700/50'
      case 'voting':
        return 'bg-blue-900/40 text-blue-300 border-blue-700/50'
      case 'approved':
        return 'bg-green-900/40 text-green-300 border-green-700/50'
      case 'executed':
        return 'bg-emerald-900/40 text-emerald-300 border-emerald-700/50'
      case 'vetoed':
        return 'bg-red-900/40 text-red-300 border-red-700/50'
      default:
        return 'bg-slate-700/40 text-slate-300 border-slate-600/50'
    }
  }

  return (
    <div
      onClick={() => onSelect(proposal)}
      className={`cursor-pointer transition-all rounded-lg border p-4 ${
        isSelected
          ? 'bg-slate-800/80 border-blue-500/60 ring-2 ring-blue-500/30'
          : 'bg-slate-800/40 border-slate-700/50 hover:border-slate-600/70 hover:bg-slate-800/50'
      } ${isVoting ? 'opacity-70' : ''}`}
    >
      {/* Header */}
      <div className="flex flex-col sm:flex-row sm:items-start sm:justify-between gap-3 mb-3">
        <div className="min-w-0 flex-1">
          <h3 className="text-base font-semibold text-white truncate">
            {proposal.title}
          </h3>
          <p className="text-xs text-slate-400 mt-1">
            Proposed by {shortAddr(proposal.proposer)}
          </p>
        </div>
        <div
          className={`whitespace-nowrap px-2 py-1 rounded text-xs font-medium border ${getStatusColor(
            proposal.status
          )}`}
        >
          {proposal.status.charAt(0).toUpperCase() + proposal.status.slice(1)}
        </div>
      </div>

      {/* Description */}
      <p className="text-sm text-slate-300 mb-3 line-clamp-2">
        {proposal.description}
      </p>

      {/* Links */}
      {(proposal.diffUrl || proposal.reviewUrl || proposal.auditUrl) && (
        <div className="flex flex-wrap gap-2 mb-3">
          {proposal.diffUrl && (
            <a
              href={proposal.diffUrl}
              target="_blank"
              rel="noopener noreferrer"
              onClick={(e) => e.stopPropagation()}
              className="text-xs px-2 py-1 rounded bg-slate-700/50 text-blue-300 hover:bg-slate-700 transition-colors"
            >
              Diff
            </a>
          )}
          {proposal.auditUrl && (
            <a
              href={proposal.auditUrl}
              target="_blank"
              rel="noopener noreferrer"
              onClick={(e) => e.stopPropagation()}
              className="text-xs px-2 py-1 rounded bg-slate-700/50 text-blue-300 hover:bg-slate-700 transition-colors"
            >
              Audit
            </a>
          )}
          {proposal.reviewUrl && (
            <a
              href={proposal.reviewUrl}
              target="_blank"
              rel="noopener noreferrer"
              onClick={(e) => e.stopPropagation()}
              className="text-xs px-2 py-1 rounded bg-slate-700/50 text-blue-300 hover:bg-slate-700 transition-colors"
            >
              Review
            </a>
          )}
        </div>
      )}

      {/* Vote statistics */}
      <div className="space-y-2">
        {/* Approval votes */}
        <div>
          <div className="flex items-center justify-between mb-1">
            <span className="text-xs font-medium text-green-300">Approve</span>
            <span className="text-xs text-slate-400">{proposal.approvalVotes} votes</span>
          </div>
          <div className="h-2 bg-slate-700 rounded-full overflow-hidden">
            <div
              className="h-full bg-green-500 transition-all"
              style={{ width: `${Math.max(2, approvalPercent)}%` }}
            />
          </div>
        </div>

        {/* Rejection votes */}
        <div>
          <div className="flex items-center justify-between mb-1">
            <span className="text-xs font-medium text-red-300">Reject</span>
            <span className="text-xs text-slate-400">{proposal.rejectionVotes} votes</span>
          </div>
          <div className="h-2 bg-slate-700 rounded-full overflow-hidden">
            <div
              className="h-full bg-red-500 transition-all"
              style={{ width: `${Math.max(2, rejectionPercent)}%` }}
            />
          </div>
        </div>

        {/* Veto votes */}
        {proposal.vetoVotes > 0 && (
          <div>
            <div className="flex items-center justify-between mb-1">
              <span className="text-xs font-medium text-orange-300">Veto</span>
              <span className="text-xs text-slate-400">{proposal.vetoVotes} votes</span>
            </div>
            <div className="h-2 bg-slate-700 rounded-full overflow-hidden">
              <div
                className="h-full bg-orange-500 transition-all"
                style={{ width: `${Math.max(2, vetoPercent)}%` }}
              />
            </div>
          </div>
        )}
      </div>

      {/* Timestamps */}
      <div className="flex flex-col sm:flex-row sm:justify-between gap-2 mt-3 text-xs text-slate-500 border-t border-slate-700/50 pt-3">
        <div>
          Created {formatDistanceToNow(new Date(proposal.createdAt * 1000), { addSuffix: true })}
        </div>
        {proposal.approvedAt && (
          <div>
            Approved {format(new Date(proposal.approvedAt * 1000), 'MMM d, yyyy')}
          </div>
        )}
      </div>
    </div>
  )
}
