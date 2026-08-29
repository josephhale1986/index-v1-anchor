# AGENTS.md — INDEX V1

## Mission
Build and verify the solvency-critical core of a fully-backed Solana basket token called INDEX.

Do not redesign the economics unless a correctness/security issue requires it. If a change is required, document the issue, the smallest safe change, and its economic effect before applying it.

## Economic model
Retail gross inflow is conceptually allocated:
- 50% JitoSOL exposure
- 25% HTTPS exposure
- 20% HAIL exposure
- 5% Liquidity Fund

The 5% Liquidity Fund is outside buyer backing. Therefore the backing-only ratio is 50:25:20, normalized to:
- JitoSOL: 52.6315789%
- HTTPS: 26.3157895%
- HAIL: 21.0526316%

Liquidity Fund deployment threshold: 25 USDC per eligible batch. LP/router automation is NOT part of the core program yet.

## Mainnet asset references
- JitoSOL: `J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn`
- HTTPS: `7sGdNQSvUGpahh6qyXB3g5gsdK9FAzZM299KyCXspump`
- HAIL: `CZV1Z24oDCDodMUA5saUfDy7T2kE7YxSid2JEbDopump`
- USDC (future router): `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`
- Jito stake pool reference: `Jito4APyf642JPZPx3hGc6WWJ8zPKtRbRs4P815Awbb`

Do not use mainnet funds or deploy to mainnet during this task.

## Founder/genesis assumptions
- Founder personally supplies the genesis backing.
- Founder does not expect reimbursement.
- Founder separately seeds initial INDEX/USDC liquidity and intends it to remain permanently locked.
- No founder-LP repayment/replacement logic belongs in V1.

## Non-negotiable invariants
1. Backing enters before INDEX is minted.
2. INDEX mint authority is a program PDA; no wallet has unrestricted mint authority.
3. Every INDEX share represents a pro-rata claim on all backing vaults.
4. `mint_in_kind` uses `ceil(Q * vault_balance / supply)` for each asset.
5. `redeem_in_kind` uses `floor(Q * vault_balance / supply)` for each asset.
6. No arbitrary admin/founder vault withdrawal instruction.
7. `finalize_genesis` is irreversible.
8. Pausing new mints must not disable ordinary in-kind redemption.
9. Solvency must not depend on Pyth, Switchboard, Jupiter, Meteora, or any off-chain price source.
10. Do not add unbacked INDEX to support LP creation.

## V1 scope
Implement/test only the core ownership contract:
- initialize_index
- genesis_deposit
- finalize_genesis
- mint_in_kind
- redeem_in_kind
- mint pause/unpause

Explicitly out of scope for the first verification pass:
- USDC retail router
- Jupiter swaps
- Jito stake-pool CPI
- Meteora CPI
- $25 automated LP deployment
- price oracles/NAV oracle
- automatic rebalancing
- governance token
- constituent replacement
- mainnet deployment

## Required first task
1. Read `docs/SPEC.md`, `docs/CODEX_HANDOFF.md`, and `docs/SECURITY_TEST_PLAN.md` completely.
2. Inspect the whole repository before editing.
3. Verify toolchain compatibility and build the existing program.
4. Fix compile/build errors with the smallest possible changes.
5. Create local-validator integration tests for every required security case.
6. Run unit tests and integration tests repeatedly until clean.
7. Produce `docs/CODEX_REPORT.md` containing:
   - toolchain versions actually used
   - build/test commands
   - all code changes
   - test results
   - unresolved risks
   - whether the core is ready for external audit
8. Stop after the core passes. Do NOT begin router/Meteora work automatically.

## Mandatory security questions
Codex must explicitly investigate these rather than assume they are safe:
- Can an unauthorized signer mint INDEX in any way?
- Can an admin/founder move backing out of a vault except through a normal redemption they own INDEX for?
- Can genesis be called twice or after finalization?
- Can minting proceed before finalization?
- Does mint pause leave redemption functional?
- Are all CPI authorities/seeds correct under Anchor 1.1.x?
- Are integer rounding directions correct for every edge case?
- Can u64/u128 arithmetic overflow or truncate in a dangerous way?
- What happens on a full-supply redemption?
- What happens with tiny mint/redeem requests?
- What happens if somebody directly transfers extra JitoSOL, HTTPS, or HAIL into a vault token account?
  - This is a known potential griefing/economic-distortion vector.
  - Test it.
  - Do not silently change the design. Document the behavior and recommend the safest V1 treatment.
- Can token-account substitution or incorrect mint accounts bypass constraints?
- Can account duplication/aliasing create unexpected behavior under Anchor 1.1.x?

## Coding rules
- Prefer clarity over cleverness.
- Keep the core program price/oracle independent.
- No `unsafe` unless absolutely unavoidable and justified in the report.
- Keep release overflow checks enabled.
- Do not weaken account constraints just to make tests pass.
- Every security-relevant fix requires a regression test.
- Use exact pinned Anchor crate versions consistently.
- Never put private keys, seed phrases, wallet exports, or API keys in the repo.
- Never run a command that sends mainnet transactions.

## Git workflow
Before editing, create a baseline commit if the repository has no history. Keep changes in logical commits when practical:
1. `baseline: index v1 starter`
2. `fix: compile core on pinned toolchain`
3. `test: add core integration/security suite`
4. `docs: codex verification report`

Do not force-push or rewrite user history.
