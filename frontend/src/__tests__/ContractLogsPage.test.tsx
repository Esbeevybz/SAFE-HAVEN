import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import { ContractLogsProvider } from '../context/ContractLogsContext'
import { ContractLogsPage } from '../pages/ContractLogsPage'
import type { ContractLogEntry } from '../types/logs'

const storedLog: ContractLogEntry = {
  id: 'log-test',
  operation: 'deposit',
  status: 'success',
  timestamp: '2026-01-15T12:00:00.000Z',
  txHash: 'a'.repeat(64),
  initiator: 'GABC1234567890123456789012345678901234567890123456789012',
  parameters: { amount: '10' },
}

describe('ContractLogsPage', () => {
  beforeEach(() => {
    const storedValues = new Map([
      ['safe-haven-contract-logs', JSON.stringify([storedLog])],
    ])
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => storedValues.get(key) ?? null,
      setItem: (key: string, value: string) => storedValues.set(key, value),
    })
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('shows persisted transaction status and expandable parameters', () => {
    render(
      <ContractLogsProvider>
        <ContractLogsPage />
      </ContractLogsProvider>,
    )

    expect(screen.getByText('Transaction History')).toBeTruthy()
    expect(screen.getByText('Success')).toBeTruthy()
    expect(screen.getByRole('link', { name: /aaaaaa/ }).getAttribute('href')).toContain('/tx/')
    fireEvent.click(screen.getByRole('button', { name: 'Show' }))
    expect(screen.getByText(/"amount": "10"/)).toBeTruthy()
  })
})
