# Property-Based Testing - Quick Reference

## One-Line Commands

```bash
# Run all property tests (default: 256 cases)
cargo test --lib tests::

# Run with 1000 cases (more thorough)
PROPTEST_CASES=1000 cargo test --lib tests::

# Run just property invariant tests
cargo test --lib tests::property_tests::

# Run just edge case tests
cargo test --lib tests::edge_case_documentation::

# Run just state machine tests
cargo test --lib tests::state_machine_tests::

# Generate verbose output for debugging
PROPTEST_VERBOSE=1 cargo test --lib tests:: -- --nocapture

# Re-run all regression tests
cargo test --lib tests::

# Single-threaded execution (debugging race conditions)
cargo test --lib tests:: -- --test-threads=1

# Run specific test
cargo test --lib tests::property_tests::prop_rate_limit_never_exceeds_max
```

## Module Structure

```
services/src/tests/
├── mod.rs                      # Exports all test modules
├── property_generators.rs      # Strategies for custom types
├── property_tests.rs           # Invariant property tests
├── state_machine_tests.rs      # Workflow state machines
├── edge_case_documentation.rs  # Boundary & special cases
└── proptest_helpers.rs         # Test utilities
```

## Properties Tested

| Property | Test | File |
|----------|------|------|
| Boundedness | Load ∈ [0.0, 100.0] | property_tests.rs |
| Monotonicity | Rate quota decreases | property_tests.rs |
| Idempotence | Whitelist always allows | property_tests.rs |
| Idempotence | Blacklist always denies | property_tests.rs |
| Consistency | Set→Get matches | property_tests.rs |
| Determinism | Same input → same decision | property_tests.rs |
| State Machine | Sequential operations valid | state_machine_tests.rs |

## Generators Available

| Generator | Returns | Range |
|-----------|---------|-------|
| `arb_ip_addr()` | IpAddr | IPv4 or IPv6 |
| `arb_request_rate()` | u32 | 1-100,000 |
| `arb_percentage()` | u8 | 0-100 |
| `arb_duration()` | Duration | 1ms-1hr |
| `arb_rate_limit_config()` | RateLimitConfig | Valid config |

## Understanding Test Failure

```
FAILED: prop_rate_limit_never_exceeds_max
seed: 42
failing input: RateLimitConfig { ip: 192.168.1.1, limit: 500 }
```

**What to do**:
1. Note the seed (42) and input
2. Run the test again - should produce same failure
3. Check `proptest-regressions/` for saved case
4. Run with verbose output: `PROPTEST_VERBOSE=1 cargo test <name>`
5. Add logging to test to understand issue

## Configuration Options

```bash
# Increase case count
PROPTEST_CASES=1000 cargo test

# Show each test case
PROPTEST_VERBOSE=1 cargo test

# Always re-run regressions
PROPTEST_REGRESSIONS=always cargo test

# Specify random seed
PROPTEST_RNG_SEED=12345 cargo test
```

## Best Practices

✅ **DO**
- Document invariants: "Rate limit never exceeds maximum"
- Use descriptive test names: `prop_rate_limit_monotonic_decrease`
- Keep generators simple and readable
- Run locally before pushing
- Review regression files

❌ **DON'T**
- Use non-deterministic generators
- Create infinitely large inputs
- Use `unwrap()` in properties
- Modify global state in tests
- Hardcode expected values

## Common Patterns

### Testing Invariants
```rust
proptest! {
    #[test]
    fn prop_my_invariant(input in arb_my_type()) {
        let result = operation(input);
        prop_assert!(result.is_valid());
    }
}
```

### Creating Generators
```rust
pub fn arb_my_type() -> impl Strategy<Value = MyType> {
    (arb_field1(), arb_field2())
        .prop_map(|(f1, f2)| MyType { f1, f2 })
}
```

### Testing State Transitions
```rust
proptest! {
    #[test]
    fn prop_valid_transition(
        initial in arb_state(),
        operation in arb_operation(),
    ) {
        let next = apply(initial, operation);
        prop_assert!(is_valid_state(&next));
    }
}
```

## Edge Cases Covered

| Category | Examples |
|----------|----------|
| Boundaries | 0, u32::MAX, 100.0, negative values |
| IP Addresses | 127.0.0.1, ::1, 255.255.255.255, 0.0.0.0 |
| Strings | Empty, 2000+ chars, special chars |
| Timing | 0ms, 1 day, concurrent access |
| Concurrency | Multi-threaded load, rate limit checks |

## Debugging Checklist

- [ ] Does test pass locally?
- [ ] Does regression exist and work?
- [ ] Can you run with verbose output?
- [ ] Does single-threaded mode pass?
- [ ] Is the invariant actually correct?
- [ ] Are there global state modifications?
- [ ] Can you reproduce with specific inputs?

## GitHub Actions

| Trigger | Cases | Time | Purpose |
|---------|-------|------|---------|
| Every push | 256 | 2min | Quick validation |
| Every PR | 256 | 2min | Quick validation |
| Main push | 1000 | 10min | Exhaustive test |
| Nightly | 5000+ | 30min | Deep validation |

## Performance Tips

```bash
# Release build is 50-70% faster
cargo test --lib tests:: --release

# Time the tests
time cargo test --lib tests::

# Run just fast tests
cargo test --lib tests::property_generators::
```

## File Locations

| File | Purpose |
|------|---------|
| `services/src/tests/mod.rs` | Test module root |
| `services/src/tests/property_tests.rs` | Invariant tests |
| `services/src/tests/state_machine_tests.rs` | Workflow tests |
| `services/src/tests/edge_case_documentation.rs` | Edge cases |
| `services/src/tests/property_generators.rs` | Type generators |
| `.github/workflows/property-tests.yml` | CI/CD config |
| `PROPTEST_IMPLEMENTATION.md` | Full documentation |
| `PROPTEST_USAGE_GUIDE.md` | Detailed guide |

## Regression Testing

```bash
# Location of regression data
services/proptest-regressions/tests-<module>-<test_name>.txt

# Format
# shrink_seed:42
# cc:1 is_ok:false seed:42
[ actual failing input ]
```

## Related Documentation

- 📖 Full Implementation: `PROPTEST_IMPLEMENTATION.md`
- 📚 Usage Guide: `PROPTEST_USAGE_GUIDE.md`
- 📋 Delivery Summary: `PROPTEST_DELIVERY_SUMMARY.md`
- 🔗 Proptest Docs: https://docs.rs/proptest/

---

**Last Updated**: 2024
**Status**: Ready for Production
**Coverage**: Rate Limiting, DDoS Protection, System Load, Whitelist/Blacklist
