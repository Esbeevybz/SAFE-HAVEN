// ============================================================
//  Wallet Verification Step — wallet connection check
// ============================================================

import { useEffect, useState } from 'react'
import { useWallet } from '../../context/WalletContext'
import { useOnboarding } from '../../context/OnboardingContext'

export function OnboardingWalletVerification() {
  const { wallet, connect, isConnecting } = useWallet()
  const { nextStep, completeStep, goToStep, verifyWallet } = useOnboarding()
  const [isVerifying, setIsVerifying] = useState(false)

  // Auto-verify when wallet is connected
  useEffect(() => {
    if (wallet && !isVerifying) {
      setIsVerifying(true)
      setTimeout(() => {
        verifyWallet()
        completeStep('wallet-verification')
        nextStep()
      }, 1500)
    }
  }, [wallet, verifyWallet, completeStep, nextStep])

  const handleConnect = async () => {
    try {
      await connect()
    } catch (error) {
      console.error('Connection failed:', error)
    }
  }

  return (
    <div className="space-y-6">
      {wallet ? (
        // Wallet connected state
        <div className="space-y-6">
          <div className="text-center space-y-3">
            <div className="inline-flex items-center justify-center w-16 h-16 rounded-full bg-gradient-to-br from-green-500/20 to-emerald-600/20 border border-green-500/30">
              <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth={2}
                className="w-8 h-8 text-green-400"
              >
                <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
              </svg>
            </div>
            <h2 className="text-2xl font-semibold text-white">Wallet Connected</h2>
            <p className="text-slate-300">
              Your wallet has been successfully verified
            </p>
          </div>

          {/* Wallet info card */}
          <div className="p-4 rounded-lg bg-slate-800/50 border border-slate-700/50 space-y-3">
            <div>
              <p className="text-xs text-slate-400 uppercase tracking-wider">Wallet Address</p>
              <p className="text-sm font-mono text-stellar-300 mt-1 break-all">{wallet.address}</p>
            </div>
            {wallet.displayAddress !== wallet.address && (
              <div>
                <p className="text-xs text-slate-400 uppercase tracking-wider">Display Name</p>
                <p className="text-sm text-slate-200 mt-1">{wallet.displayAddress}</p>
              </div>
            )}
            {wallet.networkMismatch && (
              <div className="p-3 rounded bg-yellow-900/20 border border-yellow-700/30">
                <p className="text-xs text-yellow-200">
                  ⚠️ Your wallet is on a different network. Please switch to match the app network.
                </p>
              </div>
            )}
          </div>

          {/* Features you can now access */}
          <div className="space-y-3">
            <h3 className="font-semibold text-sm text-white">You can now:</h3>
            <div className="grid gap-2">
              {[
                'Create time-locked deposits',
                'Monitor your vaults',
                'Withdraw tokens',
                'Track compound interest earnings',
              ].map((feature, idx) => (
                <div key={idx} className="flex items-start gap-2 text-sm text-slate-300">
                  <svg
                    viewBox="0 0 24 24"
                    fill="currentColor"
                    className="w-4 h-4 text-green-400 flex-shrink-0 mt-0.5"
                  >
                    <path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z" />
                  </svg>
                  {feature}
                </div>
              ))}
            </div>
          </div>

          {/* Verification animation */}
          <div className="flex justify-center py-2">
            <div className="text-center space-y-2">
              <div className="flex items-center justify-center gap-1">
                <span className="w-2 h-2 rounded-full bg-stellar-400 animate-pulse" />
                <span className="w-2 h-2 rounded-full bg-stellar-400 animate-pulse" style={{ animationDelay: '0.2s' }} />
                <span className="w-2 h-2 rounded-full bg-stellar-400 animate-pulse" style={{ animationDelay: '0.4s' }} />
              </div>
              <p className="text-xs text-slate-400">Verifying...</p>
            </div>
          </div>
        </div>
      ) : (
        // Wallet not connected state
        <div className="space-y-6">
          <div className="text-center space-y-3">
            <div className="inline-flex items-center justify-center w-16 h-16 rounded-full bg-gradient-to-br from-blue-500/20 to-blue-600/20 border border-blue-500/30">
              <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth={2}
                className="w-8 h-8 text-blue-400"
              >
                <rect x="3" y="11" width="18" height="11" rx="2" ry="2" />
                <path d="M7 11V7a2 2 0 012-2h6a2 2 0 012 2v4" />
              </svg>
            </div>
            <h2 className="text-2xl font-semibold text-white">Connect Your Wallet</h2>
            <p className="text-slate-300">
              To use SAFE-HAVEN, connect a Stellar wallet. We recommend Freighter.
            </p>
          </div>

          {/* Supported wallets */}
          <div className="space-y-3">
            <h3 className="font-semibold text-sm text-white">Supported Wallets:</h3>
            <div className="grid gap-2">
              {[
                'Freighter (recommended)',
                'xBull',
                'Albedo',
                'Lobstr',
                'Hana',
              ].map((name, idx) => (
                <div key={idx} className="flex items-center gap-2 text-sm text-slate-300">
                  <svg
                    viewBox="0 0 24 24"
                    fill="currentColor"
                    className="w-4 h-4 text-stellar-400 flex-shrink-0"
                  >
                    <path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z" />
                  </svg>
                  {name}
                </div>
              ))}
            </div>
          </div>

          {/* Info box */}
          <div className="p-4 rounded-lg bg-blue-900/20 border border-blue-700/30">
            <p className="text-sm text-blue-200 leading-relaxed">
              💡 Freighter is a browser extension that securely manages your Stellar
              wallet. Install it from the official store for your browser.
            </p>
          </div>

          {/* Connect button */}
          <button
            onClick={handleConnect}
            disabled={isConnecting}
            className="btn-primary w-full"
          >
            {isConnecting ? 'Connecting...' : 'Connect Wallet'}
          </button>

          {/* Skip option */}
          <div className="text-center">
            <p className="text-xs text-slate-400 mb-3">
              Skip this step if you've already connected or want to explore first
            </p>
            <button
              onClick={() => goToStep('completed')}
              className="text-sm text-stellar-400 hover:text-stellar-300 transition-colors"
            >
              Continue without connecting
            </button>
          </div>
        </div>
      )}
    </div>
  )
}
