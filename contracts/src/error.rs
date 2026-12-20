use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ContractError {
    /// Generic unauthorized access.
    Unauthorized = 1,
    /// Caller is not the contract admin.
    NotAdmin = 2,
    /// Requested resource was not found.
    NotFound = 3,
    /// Operation is invalid in the current state.
    InvalidState = 4,
    /// Input validation failed.
    InvalidInput = 5,
    /// Arithmetic overflow or underflow.
    ArithmeticError = 6,
    /// Insufficient balance for the requested operation.
    InsufficientBalance = 7,
    /// Operation is paused by the circuit breaker.
    CircuitBreakerPaused = 8,
    /// A state anomaly was detected and operations are halted.
    StateAnomalyDetected = 9,
    /// Oracle is unavailable or returned invalid data.
    OracleUnavailable = 10,
    /// Balance reconciliation check failed.
    BalanceReconciliationFailed = 11,
    /// Emergency pause requires multi-sig approval.
    MultiSigApprovalRequired = 12,
    /// Transaction rate limit exceeded during gradual restart.
    RateLimitExceeded = 13,
    /// Circuit breaker is not currently paused.
    CircuitBreakerNotPaused = 14,
    /// Recovery is not permitted for the current anomaly.
    RecoveryNotAllowed = 15,
}
