import { useState } from 'react'
import toast from 'react-hot-toast'
import { shortAddr, explorerTxUrl } from '../lib/format'
import type { TxStatus, Proposal } from '../types'

interface VotingPanelProps {
  proposal: Proposal
  voteTxStatus: TxStatus
  voteTxHash?: string
  voteTxError?: string
  onVote: (proposal: Proposal, approve: boolean, comment?: string) => void
  userAddress?: string
}

export function VotingPanel({
  proposal,
  voteTxStatus,
  voteTxHash,
  voteTxError,
  onVote,
  userAddress,
}: VotingPanelProps) {
  const [comment, setComment] = useState('')
  const [includeComment, setIncludeComment] = useState(false)

  const isVoting = voteTxStatus === 'signing' || voteTxStatus === 'submitting' || voteTxStatus === 'confirming'
  const hasVoted = proposal.userVote !== undefined

  const handleVote = (approve: boolean) => {
    if (!userAddress) {
      toast.error('Please connect your wallet first')
      return
    }

    if (proposal.status !== 'voting') {
      toast.error('This proposal is not accepting votes')
      return
    }

    onVote(proposal, approve, includeComment ? comment : undefined)
  }

  return (
    <div className="sticky top-20 space-y-4">
      {/* Vote result message */}
      {voteTxStatus === 'success' && voteTxHash && (
        <div className="bg-green-900/30 border border-green-700/50 rounded-lg p-4 space-y-2">
          <div className="flex items-center gap-2">
            <svg
              className="w-5 h-5 text-green-400"
              fill="currentColor"
              viewBox="0 0 20 20"
            >
              <path
                fillRule="evenodd"
                d="M10 18a8 8 0 100-16 8 8 0 000 16zm3.707-9.293a1 1 0 00-1.414-1.414L9 10.586 7.707 9.293a1 1 0 00-1.414 1.414l2 2a1 1 0 001.414 0l4-4z"
                clipRule="evenodd"
              />
            </svg>
            <p className="text-sm font-medium text-green-300">Vote submitted successfully!</p>
          </div>
          {voteTxHash && (
            <a
              href={explorerTxUrl(voteTxHash)}
              target="_blank"
              rel="noopener noreferrer"
              className="text-xs text-green-400 hover:text-green-300 break-all"
            >
              {voteTxHash}
            </a>
          )}
        </div>
      )}

      {/* Vote error message */}
      {voteTxError && (
        <div className="bg-red-900/30 border border-red-700/50 rounded-lg p-4">
          <p className="text-sm font-medium text-red-300">Vote failed</p>
          <p className="text-xs text-red-400 mt-1">{voteTxError}</p>
        </div>
      )}

      {/* Proposal details */}
      <div className="bg-slate-800/60 border border-slate-700/50 rounded-lg p-4 space-y-3">
        <h3 className="font-semibold text-white text-sm">Proposal Details</h3>

        <div className="space-y-2 text-sm">
          <div className="flex justify-between items-center">
            <span className="text-slate-400">Status</span>
            <span className="font-medium text-white capitalize">
              {proposal.status}
            </span>
          </div>
          <div className="flex justify-between items-center">
            <span className="text-slate-400">Proposer</span>
            <span className="font-mono text-xs text-blue-300">
              {shortAddr(proposal.proposer)}
            </span>
          </div>
          <div className="flex justify-between items-center">
            <span className="text-slate-400">Total Votes</span>
            <span className="font-medium text-white">
              {proposal.approvalVotes + proposal.rejectionVotes + proposal.vetoVotes}
            </span>
          </div>
        </div>

        <div className="pt-2 border-t border-slate-700/50">
          <p className="text-xs text-slate-400 mb-2">Vote Distribution</p>
          <div className="space-y-1 text-xs">
            <div className="flex justify-between">
              <span className="text-green-300">Approve: {proposal.approvalVotes}</span>
              <span className="text-slate-500">
                {proposal.approvalVotes > 0
                  ? (
                      (proposal.approvalVotes /
                        (proposal.approvalVotes +
                          proposal.rejectionVotes +
                          proposal.vetoVotes)) *
                      100
                    ).toFixed(1)
                  : 0}
                %
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-red-300">Reject: {proposal.rejectionVotes}</span>
              <span className="text-slate-500">
                {proposal.rejectionVotes > 0
                  ? (
                      (proposal.rejectionVotes /
                        (proposal.approvalVotes +
                          proposal.rejectionVotes +
                          proposal.vetoVotes)) *
                      100
                    ).toFixed(1)
                  : 0}
                %
              </span>
            </div>
            {proposal.vetoVotes > 0 && (
              <div className="flex justify-between">
                <span className="text-orange-300">Veto: {proposal.vetoVotes}</span>
                <span className="text-slate-500">
                  {(
                    (proposal.vetoVotes /
                      (proposal.approvalVotes +
                        proposal.rejectionVotes +
                        proposal.vetoVotes)) *
                    100
                  ).toFixed(1)}
                  %
                </span>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Vote buttons */}
      {proposal.status === 'voting' && !hasVoted && (
        <div className="bg-slate-800/60 border border-slate-700/50 rounded-lg p-4 space-y-3">
          <h3 className="font-semibold text-white text-sm">Cast Your Vote</h3>

          <div className="space-y-2">
            <button
              onClick={() => handleVote(true)}
              disabled={isVoting || !userAddress}
              className="btn-success w-full disabled:opacity-50 disabled:cursor-not-allowed"
            >
              {isVoting ? (
                <span className="flex items-center justify-center gap-2">
                  <div className="w-4 h-4 border-2 border-white/30 border-t-white rounded-full animate-spin" />
                  Voting...
                </span>
              ) : (
                'Vote Approve'
              )}
            </button>

            <button
              onClick={() => handleVote(false)}
              disabled={isVoting || !userAddress}
              className="btn-danger w-full disabled:opacity-50 disabled:cursor-not-allowed"
            >
              Vote Reject
            </button>
          </div>

          {/* Comment section */}
          <div className="pt-3 border-t border-slate-700/50">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={includeComment}
                onChange={(e) => setIncludeComment(e.target.checked)}
                className="rounded border border-slate-600 text-blue-500 cursor-pointer"
              />
              <span className="text-xs text-slate-400">Add comment (optional)</span>
            </label>

            {includeComment && (
              <textarea
                value={comment}
                onChange={(e) => setComment(e.target.value)}
                placeholder="Share your thoughts on this proposal..."
                className="mt-2 w-full px-3 py-2 bg-slate-900/60 border border-slate-600 rounded text-sm text-white placeholder-slate-500 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500/50"
                rows={3}
              />
            )}
          </div>
        </div>
      )}

      {/* Already voted message */}
      {hasVoted && (
        <div className="bg-blue-900/30 border border-blue-700/50 rounded-lg p-4">
          <div className="flex items-start gap-2">
            <svg
              className="w-5 h-5 text-blue-400 flex-shrink-0 mt-0.5"
              fill="currentColor"
              viewBox="0 0 20 20"
            >
              <path
                fillRule="evenodd"
                d="M18 5v8a2 2 0 01-2 2h-5l-5 4v-4H4a2 2 0 01-2-2V5a2 2 0 012-2h12a2 2 0 012 2zm-11-1a1 1 0 11-2 0 1 1 0 012 0z"
                clipRule="evenodd"
              />
            </svg>
            <div>
              <p className="text-sm font-medium text-blue-300">You have already voted</p>
              <p className="text-xs text-blue-300/80 mt-1">
                Your vote: <span className="font-semibold capitalize">{proposal.userVote ? 'Approve' : 'Reject'}</span>
              </p>
            </div>
          </div>
        </div>
      )}

      {/* Voting closed message */}
      {proposal.status !== 'voting' && (
        <div className="bg-slate-800/60 border border-slate-700/50 rounded-lg p-4 text-center">
          <p className="text-sm text-slate-400">
            Voting has ended for this proposal
          </p>
          {proposal.status === 'approved' && (
            <p className="text-xs text-green-400 mt-1">✓ Proposal approved</p>
          )}
          {proposal.status === 'vetoed' && (
            <p className="text-xs text-red-400 mt-1">✗ Proposal vetoed</p>
          )}
          {proposal.status === 'executed' && (
            <p className="text-xs text-emerald-400 mt-1">→ Proposal executed</p>
          )}
        </div>
      )}

      {/* Not connected message */}
      {!userAddress && (
        <div className="bg-amber-900/30 border border-amber-700/50 rounded-lg p-4 text-center">
          <p className="text-sm text-amber-300">
            Connect your wallet to vote
          </p>
        </div>
      )}
    </div>
  )
}
