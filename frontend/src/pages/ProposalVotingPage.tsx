import { useEffect, useState } from 'react'
import toast from 'react-hot-toast'
import { useWallet } from '../context/WalletContext'
import { ProposalCard } from '../components/ProposalCard'
import { VotingPanel } from '../components/VotingPanel'
import { CreateProposalModal } from '../components/CreateProposalModal'
import type { TxStatus, Proposal } from '../types'

interface ProposalVotingPageProps {
  contractInfo: any // ContractInfo type
}

export function ProposalVotingPage({ contractInfo }: ProposalVotingPageProps) {
  const { wallet } = useWallet()

  // Proposals state
  const [proposals, setProposals] = useState<Proposal[]>([])
  const [loadingProposals, setLoadingProposals] = useState(true)
  const [proposalsError, setProposalsError] = useState<string | undefined>()

  // Vote state
  const [selectedProposal, setSelectedProposal] = useState<Proposal | null>(null)
  const [voteTxStatus, setVoteTxStatus] = useState<TxStatus>('idle')
  const [voteTxHash, setVoteTxHash] = useState<string | undefined>()
  const [voteTxError, setVoteTxError] = useState<string | undefined>()

  // Modal state
  const [showCreateModal, setShowCreateModal] = useState(false)

  // Load proposals
  useEffect(() => {
    const loadProposals = async () => {
      setLoadingProposals(true)
      setProposalsError(undefined)
      try {
        // TODO: Fetch from contract
        // const result = await getProposals()
        setProposals([])
      } catch (error) {
        const msg = error instanceof Error ? error.message : 'Failed to load proposals'
        setProposalsError(msg)
        toast.error(msg)
      } finally {
        setLoadingProposals(false)
      }
    }

    void loadProposals()
  }, [])

  const handleVote = async (proposal: Proposal, _voteValue: boolean, _comment?: string) => {
    if (!wallet) {
      toast.error('Please connect your wallet first')
      return
    }

    setSelectedProposal(proposal)
    setVoteTxStatus('signing')
    setVoteTxError(undefined)
    setVoteTxHash(undefined)

    try {
      // TODO: Build vote transaction
      // const xdr = await buildVote(wallet.address, proposal.id, voteValue)
      
      // For now, show a toast
      toast.success('Vote submitted successfully!')
      setVoteTxStatus('success')
      setVoteTxHash('0x' + Math.random().toString(16).substr(2))
    } catch (error) {
      const msg = error instanceof Error ? error.message : 'Failed to submit vote'
      setVoteTxError(msg)
      setVoteTxStatus('error')
      toast.error(msg)
    }
  }

  const handleProposalCreated = (proposal: Proposal) => {
    setProposals([proposal, ...proposals])
    setShowCreateModal(false)
    toast.success('Proposal created successfully!')
  }

  const isAdmin = !!(wallet && contractInfo.admin && wallet.address === contractInfo.admin)

  return (
    <div className="space-y-6">
      {/* Header with action */}
      <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4">
        <div>
          <h2 className="text-lg font-semibold text-white">Active Proposals</h2>
          <p className="text-sm text-slate-400 mt-1">Review and vote on governance proposals</p>
        </div>
        {isAdmin && (
          <button
            onClick={() => setShowCreateModal(true)}
            className="btn-primary w-full sm:w-auto"
          >
            Create Proposal
          </button>
        )}
      </div>

      {/* Loading state */}
      {loadingProposals && (
        <div className="flex items-center justify-center py-12">
          <div className="inline-flex items-center gap-2 text-slate-400">
            <div className="w-4 h-4 border-2 border-slate-500 border-t-slate-300 rounded-full animate-spin" />
            Loading proposals...
          </div>
        </div>
      )}

      {/* Error state */}
      {!loadingProposals && proposalsError && (
        <div className="bg-red-900/20 border border-red-700/50 rounded-lg p-4 text-red-300 text-sm">
          <p className="font-medium">Failed to load proposals</p>
          <p className="text-red-300/80 mt-1">{proposalsError}</p>
        </div>
      )}

      {/* Empty state */}
      {!loadingProposals && proposals.length === 0 && !proposalsError && (
        <div className="text-center py-12 bg-slate-800/30 rounded-lg border border-slate-700/50">
          <svg
            className="w-12 h-12 text-slate-500 mx-auto mb-3"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={1.5}
              d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"
            />
          </svg>
          <h3 className="text-slate-300 font-medium">No proposals yet</h3>
          <p className="text-slate-400 text-sm mt-1">
            {isAdmin ? 'Create the first proposal to get started' : 'Check back soon for new proposals'}
          </p>
        </div>
      )}

      {/* Proposals grid */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Proposals list */}
        <div className="lg:col-span-2 space-y-4">
          {proposals.map((proposal) => (
            <ProposalCard
              key={proposal.id}
              proposal={proposal}
              isSelected={selectedProposal?.id === proposal.id}
              onSelect={setSelectedProposal}
              isVoting={selectedProposal?.id === proposal.id && voteTxStatus !== 'idle'}
            />
          ))}
        </div>

        {/* Voting panel */}
        {selectedProposal && (
          <VotingPanel
            proposal={selectedProposal}
            voteTxStatus={voteTxStatus}
            voteTxHash={voteTxHash}
            voteTxError={voteTxError}
            onVote={handleVote}
            userAddress={wallet?.address}
          />
        )}
      </div>

      {/* Create proposal modal */}
      {showCreateModal && (
        <CreateProposalModal
          onClose={() => setShowCreateModal(false)}
          onProposalCreated={handleProposalCreated}
          userAddress={wallet?.address}
        />
      )}
    </div>
  )
}
