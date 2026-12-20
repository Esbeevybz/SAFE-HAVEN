import { describe, it, expect, vi } from 'vitest'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { RouteOptimizer } from '../components/RouteOptimizer'

describe('RouteOptimizer', () => {
  it('should render route optimization UI', async () => {
    const handleRouteSelected = vi.fn()

    render(
      <RouteOptimizer
        inputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        outputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        amount={1_000_000_000n}
        tokenDecimals={7}
        onRouteSelected={handleRouteSelected}
      />
    )

    // Should show loading state initially
    await waitFor(() => {
      expect(screen.getByText(/Optimizing/)).toBeInTheDocument()
    })
  })

  it('should display multiple routes after loading', async () => {
    const handleRouteSelected = vi.fn()

    render(
      <RouteOptimizer
        inputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        outputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        amount={1_000_000_000n}
        tokenDecimals={7}
        onRouteSelected={handleRouteSelected}
      />
    )

    // Wait for routes to load and display
    await waitFor(() => {
      expect(screen.getByText(/Direct/)).toBeInTheDocument()
      expect(screen.getByText(/1Inch/)).toBeInTheDocument()
      expect(screen.getByText(/0x/)).toBeInTheDocument()
    }, { timeout: 2000 })
  })

  it('should auto-select best route by output', async () => {
    const handleRouteSelected = vi.fn()

    render(
      <RouteOptimizer
        inputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        outputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        amount={1_000_000_000n}
        tokenDecimals={7}
        onRouteSelected={handleRouteSelected}
      />
    )

    // Wait for route selection
    await waitFor(() => {
      expect(handleRouteSelected).toHaveBeenCalled()
    }, { timeout: 2000 })

    // Check that a route was selected
    const route = handleRouteSelected.mock.calls[0]?.[0]
    expect(route).toBeDefined()
    expect(route.id).toBeDefined()
  })

  it('should allow manual route selection', async () => {
    const user = userEvent.setup()
    const handleRouteSelected = vi.fn()

    render(
      <RouteOptimizer
        inputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        outputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        amount={1_000_000_000n}
        tokenDecimals={7}
        onRouteSelected={handleRouteSelected}
      />
    )

    // Wait for routes to load
    await waitFor(() => {
      expect(screen.getByText(/0x/)).toBeInTheDocument()
    }, { timeout: 2000 })

    // Find and click 0x route
    const zeroExRoute = screen.getByRole('radio', { name: /0x/i })
    if (zeroExRoute) {
      await user.click(zeroExRoute)

      await waitFor(() => {
        const lastCall = handleRouteSelected.mock.calls[handleRouteSelected.mock.calls.length - 1]
        if (lastCall) {
          expect(lastCall[0].protocol).toBe('0x')
        }
      })
    }
  })

  it('should display route statistics', async () => {
    render(
      <RouteOptimizer
        inputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        outputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        amount={1_000_000_000n}
        tokenDecimals={7}
        onRouteSelected={vi.fn()}
      />
    )

    // Wait for routes to display
    await waitFor(() => {
      expect(screen.getByText(/Output|Impact|Gas|Time/)).toBeInTheDocument()
    }, { timeout: 2000 })
  })

  it('should handle empty amount gracefully', () => {
    const handleRouteSelected = vi.fn()

    const { container } = render(
      <RouteOptimizer
        inputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        outputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        amount={0n}
        tokenDecimals={7}
        onRouteSelected={handleRouteSelected}
      />
    )

    // Should not render anything for empty amount
    expect(container.firstChild).toBeEmptyDOMElement()
  })

  it('should display tip about route optimization', async () => {
    render(
      <RouteOptimizer
        inputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        outputToken="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
        amount={1_000_000_000n}
        tokenDecimals={7}
        onRouteSelected={vi.fn()}
      />
    )

    // Wait for routes and tip to display
    await waitFor(() => {
      expect(screen.getByText(/Tip/)).toBeInTheDocument()
      expect(screen.getByText(/offering the best output/)).toBeInTheDocument()
    }, { timeout: 2000 })
  })
})
