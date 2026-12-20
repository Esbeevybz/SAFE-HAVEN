import type { Proposal } from '../types'

interface ProposalStatsProps {
  proposals: Proposal[]
}

export function ProposalStats({ proposals }: ProposalStatsProps) {
  const activeProposals = proposals.filter((p) => p.status === 'voting').length
  const approvedProposals = proposals.filter((p) => p.status === 'approved' || p.status === 'executed').length
  const totalVotes = proposals.reduce(
    (sum, p) => sum + p.approvalVotes + p.rejectionVotes + p.vetoVotes,
    0
  )

  const stats = [
    {
      label: 'Active Proposals',
      value: activeProposals,
      icon: '📋',
      color: 'text-blue-400',
      bgColor: 'bg-blue-900/20',
      borderColor: 'border-blue-700/50',
    },
    {
      label: 'Approved',
      value: approvedProposals,
      icon: '✓',
      color: 'text-green-400',
      bgColor: 'bg-green-900/20',
      borderColor: 'border-green-700/50',
    },
    {
      label: 'Total Votes',
      value: totalVotes,
      icon: '🗳️',
      color: 'text-purple-400',
      bgColor: 'bg-purple-900/20',
      borderColor: 'border-purple-700/50',
    },
  ]

  return (
    <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
      {stats.map((stat) => (
        <div
          key={stat.label}
          className={`${stat.bgColor} border ${stat.borderColor} rounded-lg p-4`}
        >
          <div className="flex items-center justify-between">
            <div>
              <p className="text-sm text-slate-400">{stat.label}</p>
              <p className={`text-2xl font-bold ${stat.color} mt-1`}>{stat.value}</p>
            </div>
            <span className="text-3xl opacity-50">{stat.icon}</span>
          </div>
        </div>
      ))}
    </div>
  )
}
