# Single Copy/Paste Codex Prompt — INDEX Phase 2

Copy everything inside the block below into Codex while its working directory is the `index-v1-anchor` repository root.

```text
Implement and verify Phase 2 of INDEX: the separate USDC retail-router program.

Before editing, read these files completely:
- AGENTS.md
- docs/SPEC.md
- docs/CODEX_REPORT.md
- docs/PHASE2_RETAIL_ROUTER_SPEC.md
- docs/PHASE2_SECURITY_TEST_PLAN.md

Inspect the entire repository, current Git status, branches, remotes, and tags. Confirm that work is on `phase2-retail-router` and that the annotated `v1-core-audit` tag resolves to the verified V1 baseline commit. Preserve that tag and the V1 audit baseline. Do not rewrite history, force-push, or change the verified V1 core's behavior. If a genuine V1 interface blocker is discovered, stop, document it and the smallest safe change, and request approval before modifying V1.

Build Phase 2 directly in this repository as a separate Anchor program. It is a USDC retail router with gross allocation 50% JitoSOL, 25% HTTPS, 20% HAIL, and 5% Liquidity Fund. The 95% buyer-backing portion must acquire all three constituents and enter the existing V1 core exclusively through CPI to `mint_in_kind`; the V1 PDA remains the only INDEX mint authority. The router must never have arbitrary mint authority, move V1 backing, bypass V1 account constraints, or treat an oracle/quote/DEX result as authority for solvency.

Implement checked, integer-only allocation with a documented and tested remainder rule. Add explicit per-leg maximum USDC input and minimum constituent output, a minimum final INDEX output, deadline protection, strict program/mint/vault/config binding, allowlisted narrow adapter boundaries, verified token balance deltas, safe signer seeds, user-attributed residual handling, and one-transaction atomic semantics. Re-read fresh V1 vault/supply state and ensure temporary constituent balances satisfy V1's ceil-rounded requirements immediately before CPI. Let V1 `mint_in_kind` be final authority; any mismatch must roll back the whole retail operation.

The Liquidity Fund receives 5% only from successful retail mints in canonical six-decimal USDC. Track accounted contributions separately from raw token-account balance so unsolicited transfers cannot manufacture eligibility. The $25 threshold is `25_000_000` base units and is accounting/observability only. Crossing it may update state and emit an event, but Phase 2 must not swap reserve USDC, mint protocol-owned INDEX, call Meteora, create/deploy an LP position, or expose a reserve withdrawal/sweep/deploy instruction.

Keep the first implementation locally deterministic. Put production acquisition integrations behind narrowly validated adapter interfaces. Use local mock legacy-SPL mints and deterministic mock adapter/pool programs for tests; do not depend on public RPC, mainnet liquidity, live Jupiter/Jito/Meteora, Token-2022, or an oracle. Never use real funds, deploy to devnet/mainnet, or commit credentials or keypairs.

Execute the complete plan in docs/PHASE2_SECURITY_TEST_PLAN.md. Add arithmetic/property tests, Anchor unit tests, and comprehensive actual local-validator tests, including malicious adapters, route/account substitution, rounding and overflow boundaries, stale V1 state, pause behavior, reserve donations, threshold boundaries, residual custody, and atomic rollback. For every expected failure, compare pre/post user, router, reserve, V1 vault, INDEX balance, INDEX supply, and accounting state—not just the returned error. Keep the full V1 test suite passing. Add a regression test for every security-relevant defect you fix.

Run formatting, Rust/workspace tests, economic/property tests, `anchor build`, the complete existing V1 suite, and the new Phase 2 local-validator suite until clean. Use the repository's pinned compatible Anchor/Solana/Rust setup unless concrete evidence requires a controlled adjustment. Do not weaken constraints or skip tests to obtain a pass.

Create docs/PHASE2_CODEX_REPORT.md with:
- the exact baseline/tag verification;
- architecture and trust boundaries;
- exact toolchain versions and commands;
- all changed files and reasons;
- allocation/remainder and residual-fund rules;
- adapter validation and slippage design;
- Liquidity Fund accounting and donation behavior;
- test totals and a row-by-row R-01 through R-44 result;
- proof that failed transactions leave all relevant balances/state unchanged;
- proof that no arbitrary mint, backing withdrawal, reserve deployment, or Meteora path exists;
- unresolved risks and upgrade/admin powers;
- one final status: NOT READY or READY FOR EXTERNAL SECURITY REVIEW.

Do the implementation and tests; do not merely describe them. Stop after Phase 2 is locally verified and the report is written. Do not deploy, push, open a pull request, or start automated Meteora/LP work unless I separately request it.
```
