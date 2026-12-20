# Key Management

The backend key-management module is in `services/src/key_management.rs`. It
orchestrates non-exportable keys through the `HsmKeyProvider` interface,
tracks immutable key versions and expiry metadata through `KeyRepository`, and
requires every lifecycle change to be recorded by `KeyAuditSink`.

## Production integration requirements

- Implement `HsmKeyProvider` with the deployment's HSM/KMS integration (for
  example, a PKCS#11-backed provider). Generate keys inside the device, return
  only opaque handles, and never export raw key material. `retire_key` must
  prevent new encryption/signing use while retaining historical decrypt or
  verification capability as required. `quarantine_key` must immediately block
  all use of a compromised key.
- Implement `KeyRepository` using durable, access-controlled storage with
  atomic `commit_rotation` semantics, unique versions, and a `list_all`
  implementation. The module does not provide a volatile production
  repository.
- Implement `KeyAuditSink` as an append-only, durable audit destination.
  Alert on audit write failures. Audit events intentionally exclude secret
  material and HSM handles.
- Start `run_rotation_scheduler` from a monitored application task, checking
  at least daily. Rotation defaults to 90 days; configure shorter intervals
  where policy requires. Protect scheduler access, monitor failures, and alert
  on missed rotations.
- The scheduler is an orchestration primitive, not a configured production
  job: the backend executable does not start it because this repository does
  not include an HSM/KMS adapter, durable key repository, or audit sink. Start
  it only after those dependencies are installed and health-checked. Run one
  scheduler per key domain or provide distributed locking in the repository
  adapter; the manager's in-process lock does not coordinate multiple regions.
- Restrict key creation, rotation, and compromise-reporting to authenticated,
  authorized operators. This module is not exposed as an unauthenticated API.
- Back up HSM metadata and ensure key recovery, revocation, and incident
  response procedures are tested before production use.

The module does not select or initialize an HSM, provide a concrete vendor
adapter, or claim that a deployment is compliant merely by using these
interfaces. Those integrations must be configured and independently assessed.

## Password-derived keys and compliance

`derive_password_key` uses Argon2id (RFC 9106's second recommended profile:
64 MiB memory, three iterations, four lanes) with a 16-byte-or-longer salt.
Generate salts using `generate_password_salt`; persist each salt alongside its
derived-key record, never the password. Derived bytes are zeroized when
dropped.

Argon2id is not a NIST/FIPS-approved password-based KDF. Environments requiring
NIST SP 800-132 or FIPS 140 validation must use an appropriately validated
implementation and approved parameters instead; this module alone does not
establish NIST compliance.

## Verification

Run the focused backend tests with:

```sh
cargo test --manifest-path services/Cargo.toml key_management
```
