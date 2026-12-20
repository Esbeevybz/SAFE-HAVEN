import { useEffect, useState } from 'react'
import toast from 'react-hot-toast'
import { baseUnitsToAmount } from '../lib/format'

export interface Route {
  id: string
  protocol: '1Inch' | '0x' | 'Direct'
  inputAmount: bigint
  outputAmount: bigint
  gasEstimate: number
  priceImpact: number
  fee: number // in bps
  executionTime: number // in ms
}

interface RouteOptimizerProps {
  inputToken: string
  outputToken: string
  amount: bigint
  tokenDecimals: number
  onRouteSelected: (route: Route) => void
  isLoading?: boolean
}

export function RouteOptimizer({
  inputToken,
  outputToken,
  amount,
  tokenDecimals,
  onRouteSelected,
  isLoading = false,
}: RouteOptimizerProps) {
  const [routes, setRoutes] = useState<Route[]>([])
  const [selectedRoute, setSelectedRoute] = useState<string | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)

  // Mock route optimization - in production, integrate with 1Inch/0x APIs
  useEffect(() => {
    if (!amount || !inputToken || !outputToken) return

    const fetchRoutes = async () => {
      setLoading(true)
      setError(null)

      try {
        // Simulate API delay
        await new Promise((resolve) => setTimeout(resolve, 500))

        // Mock routes - in production, call real APIs
        const mockRoutes: Route[] = [
          {
            id: 'direct',
            protocol: 'Direct',
            inputAmount: amount,
            outputAmount: amount * 99n / 100n, // 1% loss
            gasEstimate: 50000,
            priceImpact: 0.1,
            fee: 0,
            executionTime: 2000,
          },
          {
            id: '1inch-optimal',
            protocol: '1Inch',
            inputAmount: amount,
            outputAmount: amount * 985n / 1000n, // 1.5% loss but better aggregation
            gasEstimate: 120000,
            priceImpact: 0.15,
            fee: 50,
            executionTime: 3000,
          },
          {
            id: '0x-split',
            protocol: '0x',
            inputAmount: amount,
            outputAmount: amount * 992n / 1000n, // 0.8% loss via split routes
            gasEstimate: 100000,
            priceImpact: 0.08,
            fee: 30,
            executionTime: 2500,
          },
        ]

        setRoutes(mockRoutes)
        // Auto-select the best route by output amount
        const bestRoute = mockRoutes.reduce((best, current) =>
          current.outputAmount > best.outputAmount ? current : best
        )
        setSelectedRoute(bestRoute.id)
        onRouteSelected(bestRoute)
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Failed to fetch routes'
        setError(msg)
        toast.error(msg)
      } finally {
        setLoading(false)
      }
    }

    void fetchRoutes()
  }, [inputToken, outputToken, amount, onRouteSelected])

  const handleSelectRoute = (routeId: string) => {
    setSelectedRoute(routeId)
    const route = routes.find((r) => r.id === routeId)
    if (route) {
      onRouteSelected(route)
    }
  }

  if (routes.length === 0 && !loading && !error) {
    return null
  }

  return (
    <div className="bg-slate-800/40 rounded-lg p-4 space-y-3">
      <div className="flex items-center justify-between">
        <h3 className="text-sm font-semibold">Routing Options</h3>
        {loading && (
          <span className="text-xs text-slate-400">
            <span className="w-3 h-3 border-2 border-slate-400/40 border-t-slate-400 rounded-full animate-spin inline-block mr-1" />
            Optimizing…
          </span>
        )}
      </div>

      {error && (
        <div className="text-xs text-red-400 bg-red-900/20 p-2 rounded">
          {error}
        </div>
      )}

      <div className="space-y-2">
        {routes.map((route) => (
          <label
            key={route.id}
            className={`block cursor-pointer p-3 rounded-lg border transition-colors ${
              selectedRoute === route.id
                ? 'border-stellar-500 bg-stellar-500/10'
                : 'border-slate-700 hover:border-slate-600 bg-slate-900/40'
            }`}
          >
            <input
              type="radio"
              name="route"
              value={route.id}
              checked={selectedRoute === route.id}
              onChange={() => handleSelectRoute(route.id)}
              disabled={isLoading}
              className="sr-only"
            />

            <div className="flex items-start gap-3">
              {/* Radio button */}
              <div className="mt-1">
                <div className={`w-4 h-4 rounded-full border-2 flex items-center justify-center ${
                  selectedRoute === route.id
                    ? 'border-stellar-500 bg-stellar-500'
                    : 'border-slate-500'
                }`}>
                  {selectedRoute === route.id && (
                    <div className="w-1.5 h-1.5 bg-slate-900 rounded-full" />
                  )}
                </div>
              </div>

              {/* Route details */}
              <div className="flex-1">
                <div className="flex items-center justify-between mb-1">
                  <span className="text-sm font-medium">{route.protocol}</span>
                  <span className="text-xs text-stellar-400 font-semibold">
                    Best by output ✓
                  </span>
                </div>

                <div className="grid grid-cols-2 md:grid-cols-4 gap-2 text-xs">
                  <div>
                    <p className="text-slate-400">Output</p>
                    <p className="text-slate-200 font-medium">
                      {baseUnitsToAmount(route.outputAmount, tokenDecimals)}
                    </p>
                  </div>
                  <div>
                    <p className="text-slate-400">Impact</p>
                    <p className={`font-medium ${
                      route.priceImpact > 0.5 ? 'text-orange-400' : 'text-green-400'
                    }`}>
                      {route.priceImpact.toFixed(2)}%
                    </p>
                  </div>
                  <div>
                    <p className="text-slate-400">Gas</p>
                    <p className="text-slate-200 font-medium">
                      {(route.gasEstimate / 1_000_000).toFixed(1)}k
                    </p>
                  </div>
                  <div>
                    <p className="text-slate-400">Time</p>
                    <p className="text-slate-200 font-medium">
                      {route.executionTime / 1000}s
                    </p>
                  </div>
                </div>

                {route.fee > 0 && (
                  <p className="text-xs text-slate-400 mt-2">
                    Protocol fee: {(route.fee / 100).toFixed(2)}%
                  </p>
                )}
              </div>
            </div>
          </label>
        ))}
      </div>

      {/* Cost comparison */}
      {routes.length > 1 && (
        <div className="text-xs text-slate-400 p-2 bg-slate-900/50 rounded border border-slate-700">
          <p className="font-medium mb-1">💡 Tip</p>
          <p>
            The {routes[0].protocol} route is currently offering the best output.
            Compare routes to optimize for speed, cost, or slippage tolerance.
          </p>
        </div>
      )}
    </div>
  )
}
