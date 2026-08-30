# INDEX Phase 2 Codex Verification Report

## Final status

**READY FOR EXTERNAL SECURITY REVIEW**

This status applies only to the locally deterministic Phase 2 retail-router and the unchanged V1 core. It is not a mainnet-readiness or production-adapter approval.

## Post-smoke-review security remediation

A subsequent smoke security review identified and remediated three issues before a second review candidate is tagged:

1. **User signer propagation removed.** The router now performs each exact, bounded USDC leg transfer itself. The adapter CPI receives neither the user signer nor the user's USDC account, so a compromised adapter cannot retain a token delegate, change user token-account authority, or spend beyond the router-controlled transfer. The router-config PDA authenticates every router-to-adapter call with `invoke_signed`; direct adapter calls fail.
2. **Singleton initialization restricted.** Only the administrator already stored in the canonical V1 config may initialize the router and choose the configured six-decimal USDC mint and adapter. A non-V1 administrator cannot capture or brick the singleton after deployment. The future mainnet deployment ceremony must still verify that the selected mint is canonical Solana USDC.
3. **Completion observability expanded.** `RetailMintCompleted` now records actual USDC spent for every leg, every constituent amount acquired, every constituent amount deposited into V1, the reserve contribution, INDEX received, and reserve accounting. An adapter-overfill test proves residual constituents remain with the user and event values reconcile with observed deltas.

The remediation regression suite has 23 passing Phase 2 local-validator tests. The V1 source and test files remain unchanged from `v1-core-audit`.

## Baseline and repository verification

- Branch: `phase2-retail-router`.
- Starting `HEAD`: `048f9472576f96657684a9cb1e63694c8f16e43a`.
- Annotated tag object `v1-core-audit` dereferences to `048f9472576f96657684a9cb1e63694c8f16e43a`.
- `main` and `phase2-retail-router` both started at that commit.
- Tag annotation: `INDEX V1 core ready for external audit`.
- The V1 program, V1 integration test, and V1 report have no diff from `v1-core-audit`. No V1 behavior or interface was changed.
- The existing Phase 2 prompt/specification/handoff/test-plan files were untracked user-provided inputs and were preserved.
- No history was rewritten, no tag changed, and nothing was committed, pushed, deployed, or sent to a public cluster.

## Toolchain actually used

| Tool | Version |
|---|---|
| Rust | `rustc 1.91.0 (f8297e351 2025-10-28)` |
| Cargo | `cargo 1.91.0 (ea2d97820 2025-10-10)` |
| Solana CLI | `solana-cli 3.1.10 (Agave)` |
| Solana validator | `solana-test-validator 3.1.10 (Agave)` |
| Anchor CLI/crates | `1.1.2` |
| Node | `v26.7.0` |
| npm | `11.19.0` |
| Python | `3.12.3` |

The isolated toolchain used `RUSTUP_HOME=/tmp/index-v1-rustup`, `CARGO_HOME=/tmp/index-v1-cargo`, Solana under `/tmp/index-v1-solana`, and a temporary non-repository wallet at `/tmp/index-v1-test-wallet.json`.

## Architecture and trust boundaries

`retail_router` is a separate Anchor program. Its immutable singleton config binds the canonical V1 program/config/INDEX mint, all three constituent mints and V1 vaults, a V1-admin-selected six-decimal legacy-SPL USDC mint, one allowlisted adapter program, its canonical pool-authority PDA, and six exact pool accounts.

The user remains signer and owner of USDC, acquired constituents, residual constituents, and INDEX. The router transfers each exact calculated leg budget to its immutable pool account before invoking the adapter. The adapter receives no user signer or user USDC account and pays output directly into the user's bound constituent account. The router ignores adapter return data and verifies actual pre/post token deltas. It then reloads current V1 mint/vault state, recomputes V1's ceil-rounded requirements, proves the fresh acquired deltas cover them, and invokes only V1 `mint_in_kind`. V1 recalculates and remains final authority. Any later failure rolls back every earlier transfer and CPI.

The router has no INDEX mint authority, V1 vault authority, shared temporary custody, remaining-account route surface, arbitrary CPI selector, reserve signer operation, withdrawal, sweep, deployment, Meteora, oracle, or LP instruction. The local `mock_adapter` exists only to exercise this narrow CPI ABI deterministically. Its swap entrypoint requires the router-config PDA signer, preventing direct callers from draining test pools.

## Allocation, remainders, and residuals

Allocation uses a monotonic 20-base-unit cycle: `10 JitoSOL / 5 HTTPS / 4 HAIL / 1 reserve`. Complete cycles therefore implement exactly 50%/25%/20%/5%. Partial-cycle units are assigned in order to JitoSOL (first 10), HTTPS (next 5), then HAIL (next 4); the reserve receives only each completed cycle's twentieth unit. This conserves every base unit, never routes more than floor(5%) to the reserve, and avoids a discovered non-monotonicity in independent floor allocation where increasing gross input could reduce a leg budget.

Each successful leg must spend exactly its calculated budget and no more than its explicit user maximum. Each output must meet its explicit minimum. Minimum output is also the narrow adapter ABI's requested bound; actual output is determined exclusively from token deltas. Any output above V1's requirement remains in the user's own constituent account. There are no router-controlled temporary token accounts or unowned dust.

The original draft carried separate minimum and quoted-output fields. A valid legacy transaction was 1,239 bytes, exceeding Solana's 1,232-byte transaction limit. The redundant quoted-output fields were removed; passing the explicit minimum directly to the adapter preserves the security bound and makes a valid transaction fit.

## Liquidity Fund accounting and donations

On a successful retail mint, the defined reserve allocation is transferred from the user to a PDA-owned legacy-SPL USDC account. The router separately increments `accounted_undeployed_usdc`; `eligible_batches = accounted_undeployed_usdc / 25_000_000`. Threshold changes emit an event and perform no other action.

Raw reserve balance is deliberately not accounting authority. An unsolicited direct USDC transfer increases raw custody but cannot increase accounted contributions, eligibility, or a claim. There is no withdrawal, sweep, reserve-deploy, protocol INDEX mint, or Meteora path. Raw balance can exceed accounted balance permanently in Phase 2; external reviewers should treat donated excess as locked/unaccounted until a separately reviewed future phase defines treatment.

Direct constituent donations to V1 retain the documented V1 behavior: they become backing and change ratios. The router cannot ignore or socialize a stale quote; it reloads state and either acquires enough for the increased ceil requirement or atomically fails. Donations can therefore make a retail quote stale or economically unattractive, but cannot cause an underbacked mint.

## Changed files

| File | Reason |
|---|---|
| `Anchor.toml` | Register separate router/mock programs, isolated suite scripts, local validator port. |
| `Cargo.lock` | Lock new workspace program dependencies. |
| `package.json` | Separate V1 and Phase 2 test commands. |
| `programs/retail_router/Cargo.toml` | Pinned Anchor 1.1.2 router crate and V1 CPI dependency. |
| `programs/retail_router/src/lib.rs` | Immutable router, checked allocation, adapter CPIs/delta checks, fresh V1 CPI, pause, reserve accounting/events, unit/property tests. |
| `programs/mock_adapter/Cargo.toml` | Pinned local test adapter crate. |
| `programs/mock_adapter/src/lib.rs` | Deterministic exact/malicious adapter modes and PDA pool signer. |
| `tests/phase2_retail_router.js` | Actual local-validator security suite and reusable complete rollback snapshot. |
| `docs/PHASE2_CODEX_REPORT.md` | This verification record. |

No credentials or keypairs were added. Program keypairs used to build locally remain ignored under `target/`.

## Commands and results

Commands were run with the isolated toolchain environment described above.

```text
cargo fmt --all -- --check
cargo test --workspace
python3 tools/simulate.py
anchor build
anchor test --validator legacy --skip-build --provider.wallet /tmp/index-v1-test-wallet.json
anchor test --validator legacy --skip-build --script test-v1 --provider.wallet /tmp/index-v1-test-wallet.json
```

Results:

- Rust workspace: 17 tests passed (8 unchanged V1, 8 router arithmetic/property, 1 mock-adapter identity); doc tests passed.
- Existing Python economic simulation: passed.
- `anchor build`: passed for all three programs with release overflow checks and no SBF stack-verifier errors. Anchor/Rust emitted known old-macro `unexpected_cfgs` warnings only.
- Phase 2 local-validator suite: 23 grouped tests passed after smoke-review remediation.
- Unchanged V1 local-validator suite: 19 tests passed.
- No test used public RPC, mainnet assets, real funds, Token-2022, an oracle, Jupiter, Jito CPI, Meteora, or network liquidity.

The failure helper snapshots user USDC/JitoSOL/HTTPS/HAIL/INDEX, reserve USDC, all six adapter pool accounts, all three V1 vaults, total INDEX supply, accounted reserve, eligible batches, and pause state before submitting the expected-failing transaction, then deep-compares the post-state. It is used for every tested failure path, including failures after adapter transfers, after all acquisition legs, after V1 CPI, and at a threshold crossing.

## R-01 through R-44

| ID | Result | Evidence |
|---|---|---|
| R-01 | PASS | IDL has no router mint path; successful issuance occurs only through V1 CPI. |
| R-02 | PASS | Immutable V1 program/config/INDEX binding; counterfeit substitutions fail, and a non-V1 admin cannot capture singleton initialization. |
| R-03 | PASS | Constituent/vault substitutions fail with identical snapshot. |
| R-04 | PASS | No-output and underfilled legs fail; supply/vault/custody state unchanged. |
| R-05 | PASS | V1 pause makes CPI fail after acquisitions; every acquisition/pool/user/reserve/V1 delta rolls back. |
| R-06 | PASS | Deliberately impossible final INDEX minimum fails after V1 CPI; V1 mint/vaults and all prior steps roll back. |
| R-07 | PASS | Unapproved executable program substitution is rejected; direct adapter calls without the router-config PDA signer fail. |
| R-08 | PASS | No-transfer success fails delta validation; malicious return data with correct deltas is ignored safely. |
| R-09 | PASS | Exact pool/mint configuration and adapter token constraints reject wrong pairs. |
| R-10 | PASS | Generated IDL contains no reserve withdrawal/sweep/deploy instruction. |
| R-11 | PASS | Threshold test changes accounting only; no LP/Meteora CPI exists. |
| R-12 | PASS | Router has neither V1 authority nor backing-transfer instruction. |
| R-13 | PASS | Reserve/user alias rejected; exact immutable pool/vault addresses and adapter alias checks cover mutable roles. |
| R-14 | PASS | User ownership is enforced without forwarding the user signer to the adapter; router and adapter PDA seeds are enforced. |
| R-15 | PASS | Reusable full snapshot proves failed retail mints leave INDEX supply and V1 vaults unchanged. |
| R-16 | PASS | 100,000,000 input produces 50m/25m/20m/5m exactly. |
| R-17 | PASS | 20-unit cycle remainder rule is conserved, deterministic, and property-tested for monotonicity. |
| R-18 | PASS | Zero/19-unit inputs fail explicitly; 20-unit and boundary vectors covered in Rust tests. |
| R-19 | PASS | Each per-leg maximum is enforced before transfer; the adapter has no user-USDC spending authority. |
| R-20 | PASS | Each leg has independent minimum; below-minimum controlled mode fails atomically. |
| R-21 | PASS | One failed constituent cannot be masked by other legs. |
| R-22 | PASS | Final minimum failure fully rolls back. |
| R-23 | PASS | Expired deadline fails before CPI; unexpired near-boundary deadline succeeds; equality is defined valid (`now <= deadline`). |
| R-24 | PASS | V1 vault donation invalidates stale requirement and forces atomic failure. |
| R-25 | PASS | Increased ceil requirement succeeds only after matching fresh output. |
| R-26 | PASS | u128 checked intermediates, u64 checked conversions, near-limit property vectors, release overflow checks. |
| R-27 | PASS | Insufficient USDC and transfer-then-error modes leave complete snapshot unchanged. |
| R-28 | PASS | Router pause rejects retail before adapter CPI. |
| R-29 | PASS | Direct V1 redemption succeeds while router is paused. |
| R-30 | PASS | 30m direct reserve donation changes raw balance only. |
| R-31 | PASS | Exact threshold crossing updates accounted amount/batches and performs no deployment. |
| R-32 | PASS | Failed would-be crossing leaves reserve/accounting unchanged. |
| R-33 | PASS | Program is fixed to legacy SPL Token; Token-2022 substitution fails atomically. |
| R-34 | PASS | No signed off-chain quote/intent exists; each spend requires a fresh user-signed Solana transaction. |
| R-35 | PASS | No router temporary custody; explicit adapter overfill leaves one residual base unit per constituent in user-owned accounts. |
| R-36 | PASS | Zero gross/minimum/output and too-small gross paths fail explicitly. |
| R-37 | PASS | Five-decimal USDC initialization fails and leaves config absent. |
| R-38 | PASS | Unauthorized pause signer fails with unchanged state. |
| R-39 | PASS | Authorized pause changes only pause and event matches state. Config has no mutation instruction. |
| R-40 | PASS | Completion event per-leg spend/acquisition/deposit, gross/reserve/INDEX, and accounting values reconcile with observed deltas. |
| R-41 | PASS | Two distinct users transact sequentially with no attribution leak. Transactions are state-authoritative, not order-authoritative. |
| R-42 | PASS | Another user's constituent destination fails owner constraint. No shared temp account exists. |
| R-43 | PASS | V1 constituent donation increases fresh router requirement; stale acquisition fails and sufficient acquisition succeeds. |
| R-44 | PASS | Unchanged V1 validator suite: 19/19 passed on a fresh ledger. |

## Defects found and regression coverage

1. Independent floor allocation plus residual-to-one-leg was non-monotonic. Replaced with the smallest deterministic 20-unit cycle rule; Rust conservation/monotonicity and fixed-vector tests cover it.
2. Generated Anchor account parsing and the monolithic handler exceeded the SBF 4 KiB stack frame. Redundant immutable revalidation was moved to explicit binding checks and non-inlined CPI boundaries; `anchor build` now has no stack overwrite diagnostics.
3. Initial instruction data exceeded the Solana transaction limit. Redundant quoted outputs were collapsed into the already-required per-leg minimum passed to the adapter; actual deltas remain authoritative. Every successful validator test is a regression.
4. Initial valid execution slightly exceeded the default compute budget. Re-decoding six immutable pool accounts in the router was redundant: initialization validates them, config fixes their addresses, and the adapter validates token fields at CPI. They are now exact-address unchecked accounts in the router with documented safety boundaries; valid calls pass at the default budget.
5. The first failure-test helper accepted an already-started promise, creating a snapshot race. It now accepts a deferred operation and always snapshots before submission; all failure cases use it.
6. Smoke review found that forwarding the user signer to an allowlisted adapter could let a compromised adapter retain a delegate or close authority without violating balance-delta checks. The router now performs exact input transfers itself and invokes the adapter with only an authenticated router PDA signer. Regression tests inspect adapter signer exposure and user token-account owner/delegate/close-authority metadata.
7. Smoke review found that permissionless singleton initialization could be captured before the intended administrator initialized it. Initialization now requires the V1 config's existing administrator, with a funded unauthorized-initializer rollback test.
8. Smoke review found that the completion event omitted per-leg acquisition and V1-deposit data required by the specification. The event and R-40 reconciliation assertions now include all flows, including an overfill/residual case.

## Remaining risks and powers

- A production acquisition adapter is not implemented or approved. A compromised allowlisted adapter can deny service or offer poor execution within the user's signed maximum/minimum bounds, but it receives no user signer or user USDC account; verified deltas and V1's final CPI prevent it from creating underbacked INDEX.
- Solana programs cannot infer cluster identity. Router initialization is restricted to the V1 administrator, but a future mainnet ceremony and client configuration must independently verify canonical USDC `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` before initialization.
- Direct V1 constituent donations and reserve USDC donations can grief pricing/account presentation as documented, although they cannot manufacture INDEX or accounted eligibility. V1 donation treatment remains unchanged.
- The router admin can pause/unpause new retail mints only. There is no router config mutation or fund-moving admin method. V1 redemption remains independent.
- Deployed Solana programs may retain a loader upgrade authority depending on deployment procedure. No deployment occurred here; external review and any future deployment ceremony must explicitly assess/revoke or govern loader authorities.
- Large real-world routes may need production adapter designs, account tables, compute budgeting, and independent audit. Those are outside this locally deterministic phase and must not weaken the current binding/delta/V1-authority model.
