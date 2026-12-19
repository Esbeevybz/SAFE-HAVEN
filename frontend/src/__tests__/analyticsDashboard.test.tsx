import { cleanup, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { AnalyticsDashboard } from '../pages/AnalyticsDashboard'

const dashboard = {
  generated_at: '2026-12-19T10:00:00Z',
  metrics: {
    events_retained: 3,
    wallet_connections: 2,
    deposits: 1,
    withdrawals: 0,
    conversion_rate_percent: 50,
  },
  event_counts: [
    { event_type: 'wallet_connected', count: 2, last_7_days: 2 },
    { event_type: 'deposit_created', count: 1, last_7_days: 1 },
    { event_type: 'withdrawal_completed', count: 0, last_7_days: 0 },
  ],
  cohort_counts: [
    { cohort: 'new_user', count: 2 },
    { cohort: 'returning_user', count: 1 },
    { cohort: 'unknown', count: 0 },
  ],
  daily_activity: [{ date: '2026-12-19', events: 3 }],
  predictions: [
    { cohort: 'new_user', observed_events_last_7_days: 2, projected_events_next_7_days: 3 },
    { cohort: 'returning_user', observed_events_last_7_days: 1, projected_events_next_7_days: 1 },
    { cohort: 'unknown', observed_events_last_7_days: 0, projected_events_next_7_days: 0 },
  ],
}

class MockEventSource {
  static latest: MockEventSource
  onopen: (() => void) | null = null
  onerror: (() => void) | null = null
  onmessage: ((event: { data: string }) => void) | null = null
  close = vi.fn()

  constructor(readonly url: string) {
    MockEventSource.latest = this
  }
}

describe('AnalyticsDashboard', () => {
  beforeEach(() => {
    vi.stubGlobal('EventSource', MockEventSource)
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue({
        ok: true,
        json: async () => dashboard,
      }),
    )
  })

  afterEach(() => {
    cleanup()
    vi.unstubAllGlobals()
  })

  it('renders aggregate metrics and applies live dashboard updates', async () => {
    render(<AnalyticsDashboard />)

    expect(await screen.findByText('Connection-to-deposit rate')).toBeTruthy()
    expect(screen.getByText('50.0%')).toBeTruthy()

    const updated = {
      ...dashboard,
      metrics: { ...dashboard.metrics, wallet_connections: 4 },
    }
    MockEventSource.latest.onmessage?.({
      data: JSON.stringify(updated),
    })

    await waitFor(() => {
      expect(screen.getByText('4')).toBeTruthy()
    })
  })

  it('shows an explicit message when the metrics service is unavailable', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('Metrics service unavailable')))

    render(<AnalyticsDashboard />)

    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain('Metrics service unavailable')
    })
  })
})
