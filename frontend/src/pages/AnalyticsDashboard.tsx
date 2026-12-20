import { useEffect, useState } from 'react'

type Cohort = 'new_user' | 'returning_user' | 'unknown'
type BusinessEventType = 'wallet_connected' | 'deposit_created' | 'withdrawal_completed'

interface DashboardSnapshot {
  generated_at: string
  metrics: {
    events_retained: number
    wallet_connections: number
    deposits: number
    withdrawals: number
    conversion_rate_percent: number | null
  }
  event_counts: Array<{
    event_type: BusinessEventType
    count: number
    last_7_days: number
  }>
  cohort_counts: Array<{
    cohort: Cohort
    count: number
  }>
  daily_activity: Array<{
    date: string
    events: number
  }>
  predictions: Array<{
    cohort: Cohort
    observed_events_last_7_days: number
    projected_events_next_7_days: number
  }>
}

const apiBase = (import.meta.env.VITE_METRICS_API_URL || 'http://localhost:8180').replace(/\/$/, '')

const eventLabels: Record<BusinessEventType, string> = {
  wallet_connected: 'Wallet connections',
  deposit_created: 'Deposits created',
  withdrawal_completed: 'Withdrawals completed',
}

const cohortLabels: Record<Cohort, string> = {
  new_user: 'New users',
  returning_user: 'Returning users',
  unknown: 'Unclassified',
}

function isDashboardSnapshot(value: unknown): value is DashboardSnapshot {
  if (!value || typeof value !== 'object') {
    return false
  }
  const snapshot = value as Partial<DashboardSnapshot>
  return Boolean(
    snapshot.metrics &&
    Array.isArray(snapshot.event_counts) &&
    Array.isArray(snapshot.cohort_counts) &&
    Array.isArray(snapshot.daily_activity) &&
    Array.isArray(snapshot.predictions),
  )
}

function MetricCard({ label, value, detail }: { label: string; value: string; detail: string }) {
  return (
    <article className="rounded-xl border border-slate-700/60 bg-slate-900/60 p-5">
      <p className="text-sm text-slate-400">{label}</p>
      <p className="mt-2 text-2xl font-semibold text-slate-100">{value}</p>
      <p className="mt-1 text-xs text-slate-500">{detail}</p>
    </article>
  )
}

export function AnalyticsDashboard() {
  const [snapshot, setSnapshot] = useState<DashboardSnapshot | null>(null)
  const [loading, setLoading] = useState(true)
  const [connected, setConnected] = useState(false)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    let active = true
    const loadDashboard = async () => {
      try {
        const response = await globalThis.fetch(`${apiBase}/v1/dashboard`)
        if (!response.ok) {
          throw new Error(`Metrics service returned HTTP ${response.status}`)
        }
        const payload: unknown = await response.json()
        if (!isDashboardSnapshot(payload)) {
          throw new Error('Metrics service returned an invalid dashboard response')
        }
        if (active) {
          setSnapshot(payload)
          setError(null)
        }
      } catch (reason) {
        if (active) {
          setError(reason instanceof Error ? reason.message : 'Unable to load business metrics')
        }
      } finally {
        if (active) {
          setLoading(false)
        }
      }
    }

    void loadDashboard()
    const stream = new globalThis.EventSource(`${apiBase}/v1/stream`)
    stream.onopen = () => setConnected(true)
    stream.onerror = () => setConnected(false)
    stream.onmessage = (event) => {
      try {
        const payload: unknown = JSON.parse(event.data)
        if (!isDashboardSnapshot(payload)) {
          throw new Error('Metrics service sent an invalid live update')
        }
        setSnapshot(payload)
        setError(null)
      } catch (reason) {
        setError(reason instanceof Error ? reason.message : 'Unable to read a live metrics update')
      }
    }

    return () => {
      active = false
      stream.close()
    }
  }, [])

  if (loading && !snapshot) {
    return <p className="py-12 text-center text-slate-400">Loading business metrics…</p>
  }

  const maxDailyEvents = Math.max(1, ...(snapshot?.daily_activity.map((day) => day.events) ?? []))
  const conversionRate = snapshot?.metrics.conversion_rate_percent

  return (
    <section className="space-y-6" aria-label="Business analytics dashboard">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm text-slate-400">
          Aggregate activity only. Updates are {connected ? 'live' : 'reconnecting'}.
        </p>
        {snapshot && (
          <p className="text-xs text-slate-500">
            Updated {new Date(snapshot.generated_at).toLocaleString()}
          </p>
        )}
      </div>

      {error && (
        <div role="alert" className="rounded-lg border border-rose-700/50 bg-rose-950/30 px-4 py-3 text-sm text-rose-300">
          {error}
        </div>
      )}

      {snapshot && (
        <>
          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
            <MetricCard
              label="Wallet connections"
              value={snapshot.metrics.wallet_connections.toLocaleString()}
              detail={`${snapshot.event_counts.find((item) => item.event_type === 'wallet_connected')?.last_7_days ?? 0} in the last 7 days`}
            />
            <MetricCard
              label="Deposits created"
              value={snapshot.metrics.deposits.toLocaleString()}
              detail={`${snapshot.event_counts.find((item) => item.event_type === 'deposit_created')?.last_7_days ?? 0} in the last 7 days`}
            />
            <MetricCard
              label="Completed withdrawals"
              value={snapshot.metrics.withdrawals.toLocaleString()}
              detail="Events retained by the service"
            />
            <MetricCard
              label="Connection-to-deposit rate"
              value={conversionRate == null ? '—' : `${conversionRate.toFixed(1)}%`}
              detail="Deposits divided by wallet connections"
            />
          </div>

          <div className="grid gap-6 lg:grid-cols-2">
            <article className="rounded-xl border border-slate-700/60 bg-slate-900/60 p-5">
              <h2 className="font-semibold text-slate-100">Daily activity</h2>
              <p className="mt-1 text-xs text-slate-500">Recorded business events, last seven days</p>
              <div className="mt-5 space-y-3">
                {snapshot.daily_activity.map((day) => (
                  <div key={day.date} className="grid grid-cols-[5.5rem_1fr_2rem] items-center gap-3 text-sm">
                    <span className="text-slate-400">{new Date(`${day.date}T00:00:00`).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}</span>
                    <div className="h-2 overflow-hidden rounded-full bg-slate-800">
                      <div
                        className="h-full rounded-full bg-stellar-500"
                        style={{ width: `${(day.events / maxDailyEvents) * 100}%` }}
                      />
                    </div>
                    <span className="text-right text-slate-300">{day.events}</span>
                  </div>
                ))}
              </div>
            </article>

            <article className="rounded-xl border border-slate-700/60 bg-slate-900/60 p-5">
              <h2 className="font-semibold text-slate-100">Event mix</h2>
              <p className="mt-1 text-xs text-slate-500">All events currently retained</p>
              <div className="mt-5 space-y-4">
                {snapshot.event_counts.map((item) => (
                  <div key={item.event_type} className="flex items-center justify-between gap-3 text-sm">
                    <span className="text-slate-300">{eventLabels[item.event_type]}</span>
                    <span className="font-medium text-slate-100">{item.count.toLocaleString()}</span>
                  </div>
                ))}
              </div>
            </article>

            <article className="rounded-xl border border-slate-700/60 bg-slate-900/60 p-5">
              <h2 className="font-semibold text-slate-100">Cohort activity forecast</h2>
              <p className="mt-1 text-xs text-slate-500">Linear projection from aggregate daily activity; directional, not individual predictions</p>
              <div className="mt-5 space-y-4">
                {snapshot.predictions.map((prediction) => (
                  <div key={prediction.cohort} className="flex items-center justify-between gap-3 text-sm">
                    <div>
                      <p className="text-slate-300">{cohortLabels[prediction.cohort]}</p>
                      <p className="text-xs text-slate-500">{prediction.observed_events_last_7_days} events observed</p>
                    </div>
                    <p className="font-medium text-slate-100">
                      {prediction.projected_events_next_7_days.toLocaleString()} projected
                    </p>
                  </div>
                ))}
              </div>
            </article>

            <article className="rounded-xl border border-slate-700/60 bg-slate-900/60 p-5">
              <h2 className="font-semibold text-slate-100">Activity cohorts</h2>
              <p className="mt-1 text-xs text-slate-500">Counts by submitted cohort label, without user identifiers</p>
              <div className="mt-5 space-y-4">
                {snapshot.cohort_counts.map((item) => (
                  <div key={item.cohort} className="flex items-center justify-between gap-3 text-sm">
                    <span className="text-slate-300">{cohortLabels[item.cohort]}</span>
                    <span className="font-medium text-slate-100">{item.count.toLocaleString()}</span>
                  </div>
                ))}
              </div>
            </article>
          </div>
        </>
      )}

      {!snapshot && !loading && !error && (
        <p className="py-12 text-center text-slate-400">No analytics data is available yet.</p>
      )}
    </section>
  )
}
