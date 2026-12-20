import { useState } from 'react'
import toast from 'react-hot-toast'
import type { Proposal } from '../types'

interface CreateProposalModalProps {
  onClose: () => void
  onProposalCreated: (proposal: Proposal) => void
  userAddress?: string
}

export function CreateProposalModal({
  onClose,
  onProposalCreated,
  userAddress,
}: CreateProposalModalProps) {
  const [title, setTitle] = useState('')
  const [description, setDescription] = useState('')
  const [diffUrl, setDiffUrl] = useState('')
  const [auditUrl, setAuditUrl] = useState('')
  const [isSubmitting, setIsSubmitting] = useState(false)
  const [errors, setErrors] = useState<Record<string, string>>({})

  const validateForm = () => {
    const newErrors: Record<string, string> = {}

    if (!title.trim()) {
      newErrors.title = 'Title is required'
    }
    if (!description.trim()) {
      newErrors.description = 'Description is required'
    }
    if (!diffUrl.trim()) {
      newErrors.diffUrl = 'Diff URL is required'
    } else if (!isValidUrl(diffUrl)) {
      newErrors.diffUrl = 'Please enter a valid URL'
    }
    if (!auditUrl.trim()) {
      newErrors.auditUrl = 'Audit URL is required'
    } else if (!isValidUrl(auditUrl)) {
      newErrors.auditUrl = 'Please enter a valid URL'
    }

    setErrors(newErrors)
    return Object.keys(newErrors).length === 0
  }

  const isValidUrl = (url: string) => {
    try {
      new URL(url)
      return true
    } catch {
      return false
    }
  }

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault()

    if (!validateForm()) {
      toast.error('Please fix the errors below')
      return
    }

    setIsSubmitting(true)

    try {
      // TODO: Submit proposal to contract
      // const result = await buildProposeUpgrade(
      //   userAddress,
      //   "current_version",
      //   "new_version",
      //   diffUrl,
      //   auditUrl,
      // )

      // For now, create a mock proposal
      const mockProposal: Proposal = {
        id: Math.floor(Math.random() * 1000),
        title,
        description,
        proposer: userAddress || '',
        status: 'review',
        approvalVotes: 0,
        rejectionVotes: 0,
        vetoVotes: 0,
        diffUrl,
        auditUrl,
        reviewUrl: '',
        createdAt: Math.floor(Date.now() / 1000),
        approvedAt: undefined,
        userVote: undefined,
      }

      onProposalCreated(mockProposal)
    } catch (error) {
      const msg = error instanceof Error ? error.message : 'Failed to create proposal'
      toast.error(msg)
    } finally {
      setIsSubmitting(false)
    }
  }

  return (
    <div className="fixed inset-0 bg-black/60 backdrop-blur-sm flex items-center justify-center z-50 p-4">
      <div className="bg-slate-900 border border-slate-700/50 rounded-2xl shadow-2xl max-w-2xl w-full max-h-[90vh] overflow-y-auto">
        {/* Header */}
        <div className="sticky top-0 border-b border-slate-700/50 bg-slate-900 px-6 py-4 flex items-center justify-between">
          <h2 className="text-xl font-bold text-white">Create New Proposal</h2>
          <button
            onClick={onClose}
            className="text-slate-400 hover:text-slate-300 transition-colors"
          >
            <svg
              className="w-6 h-6"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={2}
                d="M6 18L18 6M6 6l12 12"
              />
            </svg>
          </button>
        </div>

        {/* Form */}
        <form onSubmit={handleSubmit} className="p-6 space-y-6">
          {/* Title */}
          <div>
            <label className="block text-sm font-medium text-white mb-2">
              Proposal Title *
            </label>
            <input
              type="text"
              value={title}
              onChange={(e) => {
                setTitle(e.target.value)
                if (errors.title) {
                  const newErrors = { ...errors }
                  delete newErrors.title
                  setErrors(newErrors)
                }
              }}
              placeholder="e.g., Upgrade to v2.0"
              className={`w-full px-4 py-2 bg-slate-800/60 border rounded-lg text-white placeholder-slate-500 focus:outline-none focus:ring-2 focus:ring-blue-500/50 transition-all ${
                errors.title ? 'border-red-500/50 focus:ring-red-500/50' : 'border-slate-600/50 focus:border-blue-500'
              }`}
            />
            {errors.title && (
              <p className="text-xs text-red-400 mt-1">{errors.title}</p>
            )}
          </div>

          {/* Description */}
          <div>
            <label className="block text-sm font-medium text-white mb-2">
              Description *
            </label>
            <textarea
              value={description}
              onChange={(e) => {
                setDescription(e.target.value)
                if (errors.description) {
                  const newErrors = { ...errors }
                  delete newErrors.description
                  setErrors(newErrors)
                }
              }}
              placeholder="Detailed description of the proposal and its benefits..."
              rows={4}
              className={`w-full px-4 py-2 bg-slate-800/60 border rounded-lg text-white placeholder-slate-500 focus:outline-none focus:ring-2 focus:ring-blue-500/50 transition-all resize-none ${
                errors.description
                  ? 'border-red-500/50 focus:ring-red-500/50'
                  : 'border-slate-600/50 focus:border-blue-500'
              }`}
            />
            {errors.description && (
              <p className="text-xs text-red-400 mt-1">{errors.description}</p>
            )}
            <p className="text-xs text-slate-400 mt-1">
              {description.length}/500 characters
            </p>
          </div>

          {/* Diff URL */}
          <div>
            <label className="block text-sm font-medium text-white mb-2">
              Diff URL *
            </label>
            <input
              type="url"
              value={diffUrl}
              onChange={(e) => {
                setDiffUrl(e.target.value)
                if (errors.diffUrl) {
                  const newErrors = { ...errors }
                  delete newErrors.diffUrl
                  setErrors(newErrors)
                }
              }}
              placeholder="https://github.com/yourrepo/compare/..."
              className={`w-full px-4 py-2 bg-slate-800/60 border rounded-lg text-white placeholder-slate-500 focus:outline-none focus:ring-2 focus:ring-blue-500/50 transition-all ${
                errors.diffUrl ? 'border-red-500/50 focus:ring-red-500/50' : 'border-slate-600/50 focus:border-blue-500'
              }`}
            />
            {errors.diffUrl && (
              <p className="text-xs text-red-400 mt-1">{errors.diffUrl}</p>
            )}
            <p className="text-xs text-slate-400 mt-1">
              Link to code changes (GitHub diff, etc.)
            </p>
          </div>

          {/* Audit URL */}
          <div>
            <label className="block text-sm font-medium text-white mb-2">
              Audit/Review URL *
            </label>
            <input
              type="url"
              value={auditUrl}
              onChange={(e) => {
                setAuditUrl(e.target.value)
                if (errors.auditUrl) {
                  const newErrors = { ...errors }
                  delete newErrors.auditUrl
                  setErrors(newErrors)
                }
              }}
              placeholder="https://github.com/audit-report/..."
              className={`w-full px-4 py-2 bg-slate-800/60 border rounded-lg text-white placeholder-slate-500 focus:outline-none focus:ring-2 focus:ring-blue-500/50 transition-all ${
                errors.auditUrl
                  ? 'border-red-500/50 focus:ring-red-500/50'
                  : 'border-slate-600/50 focus:border-blue-500'
              }`}
            />
            {errors.auditUrl && (
              <p className="text-xs text-red-400 mt-1">{errors.auditUrl}</p>
            )}
            <p className="text-xs text-slate-400 mt-1">
              Link to audit report or security review
            </p>
          </div>

          {/* Info box */}
          <div className="bg-blue-900/20 border border-blue-700/50 rounded-lg p-4">
            <p className="text-xs text-blue-300">
              <strong>Note:</strong> Once created, the proposal will enter the review phase. A reviewer must approve it before voting begins.
            </p>
          </div>

          {/* Footer */}
          <div className="flex flex-col sm:flex-row gap-3 pt-4 border-t border-slate-700/50">
            <button
              type="button"
              onClick={onClose}
              className="btn-secondary flex-1"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isSubmitting}
              className="btn-primary flex-1 disabled:opacity-50 disabled:cursor-not-allowed"
            >
              {isSubmitting ? (
                <span className="flex items-center justify-center gap-2">
                  <div className="w-4 h-4 border-2 border-white/30 border-t-white rounded-full animate-spin" />
                  Creating...
                </span>
              ) : (
                'Create Proposal'
              )}
            </button>
          </div>
        </form>
      </div>
    </div>
  )
}
