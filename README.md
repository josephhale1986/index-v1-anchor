# INDEX V1 Anchor Starter

A starter implementation of the solvency-critical core for the proposed fully-backed Solana basket token.

## Current design

Retail economics (implemented later in a separate router):

- 50% gross inflow -> JitoSOL exposure
- 25% -> HTTPS
- 20% -> HAIL
- 5% -> Liquidity Fund
- Liquidity Fund becomes eligible for protocol LP deployment in 25-USDC batches

The core contract itself is intentionally **price/oracle independent**. It supports:

- PDA-controlled INDEX mint
- PDA backing vaults
- founder-funded one-time genesis
- irreversible `finalize_genesis`
- proportional `mint_in_kind`
- proportional `redeem_in_kind`
- admin pause of **new mints only**

It does **not** yet include Jupiter, Meteora, Jito stake-pool CPI, price oracles, or automatic rebalancing.

## Constituent mints used by the design

- JitoSOL: `J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn`
- HTTPS: `7sGdNQSvUGpahh6qyXB3g5gsdK9FAzZM299KyCXspump`
- HAIL: `CZV1Z24oDCDodMUA5saUfDy7T2kE7YxSid2JEbDopump`

See [`docs/SPEC.md`](docs/SPEC.md) for the complete reference model.

## Development program ID

`CQWjRWL94yreqAr8jfxr6WTHCZ8msTTFDicz5hR6HdUn`

This is only a development placeholder. Replace it with the keypair-derived program ID before deployment.

## Toolchain target

The starter targets Anchor `1.1.2`. Current Anchor v1 uses the newer CPI API and targets Solana 3.x. Install matching Anchor/Solana tooling before building.

## Local economic simulation

```bash
python3 tools/simulate.py
```

## Intended build sequence

1. Replace the development program ID with the real deploy keypair ID.
2. Install Anchor/Solana toolchain.
3. `anchor build`
4. Add local-validator integration tests for genesis, mint, redeem, rounding, pause behavior, unauthorized callers, and direct vault donations.
5. Audit the core before adding a retail router.
6. Add the USDC router as a separate program/client layer.
7. Add protocol LP manager only after the router is tested.

## Security note

This is a **starter implementation, not audited production code**. It has not been compiled in the ChatGPT execution environment because Rust/Anchor/Solana tooling is not installed there. Treat it as the concrete V1 codebase to compile, test, review, fuzz, and audit before any mainnet deployment or deposits.

## Codex handoff

This repository now includes project-level Codex instructions:

- [`AGENTS.md`](AGENTS.md) — persistent architectural/security rules
- [`docs/CODEX_HANDOFF.md`](docs/CODEX_HANDOFF.md) — next-task execution brief
- [`docs/SECURITY_TEST_PLAN.md`](docs/SECURITY_TEST_PLAN.md) — acceptance matrix
- [`docs/LOCAL_SETUP.md`](docs/LOCAL_SETUP.md) — local toolchain/repo setup

From the repository root, initialize Git if needed and launch Codex:

```bash
git init
git add .
git commit -m "baseline: index v1 starter"
codex
```

Suggested first instruction to Codex:

> Read AGENTS.md, docs/SPEC.md, docs/CODEX_HANDOFF.md, and docs/SECURITY_TEST_PLAN.md. Execute the V1 core verification task exactly as specified. Compile the current program on the pinned Anchor/Solana toolchain, fix only necessary compatibility/correctness issues, add the complete local-validator security/integration suite, run it to completion, and write docs/CODEX_REPORT.md. Do not add the USDC router, Jupiter, Jito CPI, Meteora CPI, or mainnet deployment yet.

- [`docs/CODEX_PROMPT.md`](docs/CODEX_PROMPT.md) — one-shot copy/paste Codex task
