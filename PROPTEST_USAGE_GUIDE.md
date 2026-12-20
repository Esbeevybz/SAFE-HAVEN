# Property-Based Testing Usage Guide

## Quick Start

### Running All Property Tests

```bash
cd services
cargo test --lib tests::
```

This runs all property-based tests with default configuration (256 test cases per property).

### Running Specific Test Suites

```bash
# Property invariant tests only
cargo test --lib tests::property_tests::

# State machine workflow tests
cargo test --lib tests::state_machine_tests::

# Edge case tests only
cargo test --lib tests::edge_case_documentation::

# Generator tests only
cargo test --lib tests::property_generators::
```

## Understanding Test Output

### Successful Test Run

```
test tests::property_tests::prop_rate_limit_never_exceeds_max ... ok
test tests::property_tests::prop_rate_limit_monotonic_decrease ... ok
test tests::state_machine_tests::prop_rate_limiter_state_machine ... ok
...

test result: ok. 15 passed; 0 failed; 0 ignored; 5 measured
```

### Failed Test Example

```
thread 'tests::property_tests::prop_rate_limit_never_exceeds_max' panicked at 
'assertion failed: remaining <= limit', services/src/tests/property_tests.rs:35:16
   with seed: 12345 for input: RateLimitConfig { ... }
```

When a property test fails, Proptest:
1. Shows the failing seed
2. Saves minimal reproducers to `proptest-regressions/`
3. Outputs the exact input that caused the failure

## Customizing Test Execution

### Controlling Case Count

```bash
# Run 1000 cases per property (more thorough)
PROPTEST_CASES=1000 cargo test --lib tests::

# Run 50 cases (quick validation)
PROPTEST_CASES=50 cargo test --lib tests::

# Recommended: 256 (default), 1000 (pre-commit), 5000 (nightly)
```

### Enabling Verbose Output

```bash
# Show each test case
PROPTEST_VERBOSE=1 cargo test --lib tests::

# Full debug output
PROPTEST_VERBOSE=2 cargo test --lib tests::
```

### Running Regression Tests

After a property test fails, it's saved for regression testing:

```bash
# Run saved failing cases
cargo test --lib tests::

# Always re-run regressions (even if they originally passed)
PROPTEST_REGRESSIONS=always cargo test --lib tests::

# Regenerate regressions (delete old ones and create new)
PROPTEST_REGRESSIONS=never cargo test --lib tests::
```

### Single-Threaded Execution

Useful for debugging race conditions:

```bash
cargo test --lib tests:: -- --test-threads=1
```

## Interpreting Test Properties

### Understanding Invariants

Each property test documents an invariant that should hold. For example:

```rust
/// Property: Rate limit should never exceed the configured maximum.
/// 
/// For any IP and limit configuration, the remaining count should never be negative
/// and should never exceed the original limit.
#[test]
fn prop_rate_limit_never_exceeds_max(
    ip in arb_ip_addr(),
    limit in arb_request_rate(),
) {
    // Test implementation
    prop_assert!(remaining <= limit, 
        "Remaining {} should not exceed limit {}", remaining, limit);
}
```

This tests that:
- Input: Any IP and rate limit value
- Invariant: Remaining quota never exceeds the original limit
- Failure case: If a generated input violates the invariant, Proptest shrinks it to the minimal case

### Common Invariant Types

| Invariant | Meaning | Example |
|-----------|---------|---------|
| **Idempotence** | Same operation repeated = single operation | Whitelist check always says allowed |
| **Monotonicity** | Property only increases/decreases | Rate quota decreases monotonically |
| **Boundedness** | Value within valid range | Load ∈ [0.0, 100.0] |
| **Determinism** | Same input = same output | Prioritization decisions consistent |
| **Commutativity** | Order doesn't matter | a + b = b + a |
| **Associativity** | Grouping doesn't matter | (a + b) + c = a + (b + c) |

## Debugging Failed Properties

### Step 1: Understand the Failure

```
FAILED: prop_rate_limit_never_exceeds_max
seed: 42
failing input: RateLimitConfig { 
    ip: 192.168.1.1, 
    limit: 500 
}
```

### Step 2: Reproduce Locally

```bash
# Re-run just this test
cargo test --lib tests::property_tests::prop_rate_limit_never_exceeds_max

# This automatically loads and re-runs the saved failing case
```

### Step 3: Inspect Regression File

```bash
cat services/proptest-regressions/tests-property_tests-prop_rate_limit_never_exceeds_max.txt
```

Output:
```
# shrink_seed:42
# cc:1 is_ok:false seed:42
[ actual failing input bytes ]
```

### Step 4: Add Detailed Logging

```rust
#[test]
fn prop_rate_limit_never_exceeds_max(
    ip in arb_ip_addr(),
    limit in arb_request_rate(),
) {
    eprintln!("Testing with ip={}, limit={}", ip, limit);
    
    let config = IpRateLimitConfig::default();
    let limiter = RateLimiter::new(config, ...);
    
    eprintln!("About to call check_limit");
    match limiter.check_limit(ip, limit) {
        Ok(remaining) => {
            eprintln!("Got remaining={}", remaining);
            prop_assert!(remaining <= limit);
        }
        Err(e) => eprintln!("Got error: {}", e),
    }
}
```

Then run with:
```bash
PROPTEST_VERBOSE=1 cargo test --lib tests::property_tests::prop_rate_limit_never_exceeds_max -- --nocapture
```

## Working with Generators

### Using Existing Generators

```rust
#[test]
fn my_property_test(
    ip in arb_ip_addr(),           // Any valid IP
    rate in arb_request_rate(),    // 1-100,000
    pct in arb_percentage(),       // 0-100
) {
    // Test implementation
}
```

### Creating Custom Generators

```rust
// In property_generators.rs
pub fn arb_my_type() -> impl Strategy<Value = MyType> {
    (
        arb_some_field(),
        arb_another_field(),
    )
        .prop_map(|(field1, field2)| MyType {
            field1,
            field2,
        })
}

// Add tests for the generator
proptest! {
    #[test]
    fn prop_my_type_valid(val in arb_my_type()) {
        // Verify generator produces valid values
        prop_assert!(val.is_valid());
    }
}
```

### Understanding Strategy Combinators

| Combinator | Purpose | Example |
|-----------|---------|---------|
| `prop_oneof!` | Pick one strategy | `prop_oneof![strategy_a \| strategy_b]` |
| `prop_map` | Transform values | `any::<u32>().prop_map(\|x\| x % 100)` |
| `prop_flat_map` | Dependent generation | Generate size, then collection |
| `prop_filter` | Conditional generation | Filter invalid values |
| `prop_flat_map_union` | Weight strategies | `union(1 in strategy_a \| 10 in strategy_b)` |

Example with filtering:

```rust
pub fn arb_bounded_rate() -> impl Strategy<Value = u32> {
    arb_request_rate()
        .prop_filter(
            "rate must be < 10000",
            |rate| *rate < 10000,
        )
}
```

## State Machine Testing

### Understanding State Machines

The state machine tests model a system as:
- **State**: Current condition (e.g., RateLimiterState)
- **Operations**: Actions that modify state (e.g., CheckLimit)
- **Invariants**: Properties that must hold after each operation
- **Transitions**: How operations change state

### Reading State Machine Tests

```rust
proptest_state_machine! {
    #[test]
    fn prop_rate_limiter_state_machine(
        initial_config in arb_rate_limit_config(),
    ) -> BoxedStrategy<Self::Tree> {
        // 1. Create initial state
        let rate_limiter = Arc::new(RateLimiter::new(...));
        Just(RateLimiterState::new(rate_limiter))
            .boxed()
    }

    fn transitions(state: &RateLimiterState) -> BoxedStrategy<RateLimiterOperation> {
        // 2. Generate possible next operations
        RateLimiterOperation::arb().boxed()
    }

    fn apply(
        mut state: RateLimiterState,
        op: RateLimiterOperation,
    ) -> BoxedStrategy<RateLimiterState> {
        // 3. Apply operation and return new state
        match op {
            SetSystemLoad { load } => {
                state.rate_limiter.set_system_load(load);
                Just(state).boxed()
            }
            // ...
        }
    }

    fn invariants(state: &RateLimiterState) {
        // 4. Check invariants after each operation
        prop_assert_eq!(
            state.total_checks,
            state.request_count + state.blocked_count,
        );
    }
}
```

### Interpreting State Machine Failures

If a state machine test fails, the output shows the sequence of operations:

```
State machine found violating sequence:
1. Operation::CheckLimit { ip: 192.168.1.1, limit: 500 }
   → State: request_count=1, blocked_count=0, total_checks=1
2. Operation::SetSystemLoad { load: 50.0 }
   → State: request_count=1, blocked_count=0, total_checks=1
3. Operation::CheckLimit { ip: 192.168.1.2, limit: 500 }
   → State: request_count=2, blocked_count=0, total_checks=2
   INVARIANT VIOLATED: total_checks=2, but request_count + blocked_count=2 ✓ (this passed)
```

## Performance Optimization

### Measuring Test Speed

```bash
# Time the property tests
time cargo test --lib tests:: --release

# Release build runs faster but takes longer to compile
cargo test --lib tests:: --release  # Usually 50-70% faster
```

### Profiling Slow Tests

```bash
# See which test takes longest
cargo test --lib tests:: -- --nocapture --test-threads=1 | sort -t: -k3 -n

# Profile specific test
perf record cargo test --lib tests::state_machine_tests::
perf report
```

### Optimizing Generators

Generators that create large structures slow down testing:

```rust
// Slow: Creates 1000-item lists
pub fn arb_large_config() -> impl Strategy<Value = Config> {
    prop::collection::vec(any::<u32>(), 1000..10000)
        .prop_map(|items| Config { items })
}

// Fast: Smaller collections with smaller values
pub fn arb_small_config() -> impl Strategy<Value = Config> {
    prop::collection::vec(1u32..1000, 1..100)
        .prop_map(|items| Config { items })
}
```

## Continuous Integration

### Local Pre-commit Hook

```bash
#!/bin/bash
# .githooks/pre-commit

cd services
PROPTEST_CASES=256 cargo test --lib tests:: || {
    echo "Property tests failed!"
    exit 1
}
```

Install:
```bash
git config core.hooksPath .githooks
chmod +x .githooks/pre-commit
```

### GitHub Actions

Property tests run automatically on:
- **Every push**: 256 cases (quick validation)
- **Every PR**: 256 cases (quick validation)
- **Main branch push**: 1000 cases (exhaustive)

View results:
```bash
# In GitHub Actions tab, click on "Property-Based Testing" workflow
```

## Tips and Best Practices

### ✅ DO

- **Document invariants**: Explain what property is being tested and why
- **Use descriptive names**: `prop_rate_limit_never_exceeds_max` not `test_1`
- **Test edge cases explicitly**: Use edge_case_documentation.rs
- **Keep generators simple**: Easy to understand = easy to trust
- **Run locally before pushing**: `cargo test --lib tests::`
- **Review regression files**: Understand what failed and why

### ❌ DON'T

- **Don't create non-deterministic generators**: Same seed should produce same value
- **Don't use `unwrap()` in properties**: Use `prop_assert!` instead
- **Don't create infinitely large inputs**: Will timeout tests
- **Don't modify global state**: Can cause test interference
- **Don't ignore shrinking**: Minimal examples are most valuable
- **Don't hardcode expected values**: Use properties instead

### 🔍 Debugging Checklist

- [ ] Does test pass locally with same seed?
- [ ] Does test pass with PROPTEST_CASES=50?
- [ ] Does regression file exist and is readable?
- [ ] Does verbose output show what's being tested?
- [ ] Can you reproduce with specific input values?
- [ ] Are there concurrent modifications to state?
- [ ] Is the invariant actually correct?

## Examples

### Example 1: Testing Commutativity

```rust
proptest! {
    #[test]
    fn prop_rate_limit_order_independent(
        ip in arb_ip_addr(),
        limit1 in arb_request_rate(),
        limit2 in arb_request_rate(),
    ) {
        let limiter = RateLimiter::new(...);
        
        // Check in one order
        let _ = limiter.check_limit(ip, limit1);
        let first_state = limiter.get_system_load();
        
        // Reset and check in reverse order  
        let limiter2 = RateLimiter::new(...);
        let _ = limiter2.check_limit(ip, limit2);
        let second_state = limiter2.get_system_load();
        
        // Final state should be independent of order
        prop_assert_eq!(first_state, second_state);
    }
}
```

### Example 2: Testing Bounds

```rust
proptest! {
    #[test]
    fn prop_all_values_bounded(
        values in prop::collection::vec(any::<i32>(), 1..100),
    ) {
        for val in values {
            let bounded = bound_value(val, -100, 100);
            prop_assert!(bounded >= -100 && bounded <= 100);
            prop_assert!(bounded.abs() <= 100);
        }
    }
}
```

### Example 3: Testing Transitions

```rust
proptest! {
    #[test]
    fn prop_valid_state_transitions(
        initial_state in arb_initial_state(),
        operations in prop::collection::vec(arb_operation(), 1..50),
    ) {
        let mut state = initial_state;
        
        for op in operations {
            let next_state = apply_operation(state, op.clone());
            
            // Verify transition is valid
            prop_assert!(is_valid_transition(&state, &next_state));
            
            // Verify invariants maintained
            prop_assert!(state.check_invariants());
            
            state = next_state;
        }
    }
}
```

## Troubleshooting

### "Flaky test - passes sometimes, fails sometimes"

**Cause**: Usually concurrent modification or randomness
**Solution**: 
- Run with `--test-threads=1`
- Check for `Arc<Mutex<>>` or `RwLock` issues
- Verify no randomness in test code

### "Test times out after 5 minutes"

**Cause**: Generator creates too large inputs or infinite loops
**Solution**:
- Reduce case count: `PROPTEST_CASES=10`
- Simplify generator
- Add timeout to generator: `.prop_filter(limit_size)`

### "Shrinking takes too long"

**Cause**: Complex input or slow operation
**Solution**:
- Simplify the operation
- Use `prop_flat_map` for better shrinking
- Increase shrink timeout: `PROPTEST_REGRESSIONS=never`

### "Same seed produces different results"

**Cause**: Non-deterministic generator or concurrent modification
**Solution**:
- Remove `rand` or randomness from generator
- Use `Arc<Mutex<>>` for shared state
- Check for thread creation in tests

## Further Reading

- [Proptest Book](https://docs.rs/proptest/)
- [Property-Based Testing in Rust](https://nnethercote.github.io/2018/08/08/filtering-data-with-proptest.html)
- [Finding Edge Cases](https://hypothesis.works/articles/what-is-property-based-testing/)
- [State Machine Testing](https://www.cs.kent.ac.uk/people/staff/dc/eprints/formalPubs/quickcheck-2000.pdf)
