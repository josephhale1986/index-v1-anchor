# Codex Handoff — INDEX V1 Core Verification

## Goal
Take the existing Anchor starter from "design-concrete but uncompiled here" to a locally compiling, locally tested V1 core suitable for external security review.

The current program is intentionally narrow. Do not expand feature scope during this pass.

## Recommended toolchain target
Use the versions pinned/compatible with this repository unless build evidence requires a controlled adjustment:
- Anchor CLI/crates: 1.1.2
- Solana CLI: 3.1.x (3.1.10 is a known CI-tested pairing)
- Rust: >= 1.89
- Node.js: >= 20.18
- Python 3 for `tools/simulate.py`

Record exact installed versions in `docs/CODEX_REPORT.md`.

## Repository map
- `programs/index_core/src/lib.rs` — solvency-critical Anchor program
- `docs/SPEC.md` — economic/reference specification
- `AGENTS.md` — persistent project instructions and invariants
- `docs/SECURITY_TEST_PLAN.md` — acceptance/security test matrix
- `tools/simulate.py` — off-chain economic sanity checks
- `Anchor.toml` / Cargo files — pinned build configuration

## Phase A — Baseline and build
Run and capture results for:

```bash
rustc --version
cargo --version
solana --version
anchor --version
node --version
python3 --version
```

Then:

```bash
cargo fmt --all -- --check
cargo test --workspace
anchor build
```

If the build fails, fix only what is required for Anchor 1.1.2/Solana 3.1.x compatibility and explain each fix.

## Phase B — Local validator integration tests
Create a proper test harness using local test mints for JitoSOL/HTTPS/HAIL. Do not require the real mainnet mints for local correctness tests.

At minimum test:
1. initialize succeeds once and fails on duplicate PDA initialization.
2. genesis transfers all three assets before minting supply.
3. zero amounts fail.
4. genesis cannot run twice.
5. finalization before funded genesis fails.
6. finalize succeeds after genesis and cannot be repeated.
7. public mint before finalization fails.
8. post-finalization genesis fails.
9. proportional mint math is exact for divisible cases.
10. proportional mint uses ceiling in non-divisible cases.
11. proportional redemption uses floor in non-divisible cases.
12. full-supply redemption returns the complete vault balances and burns supply to zero.
13. unauthorized account/mint substitutions fail.
14. user cannot mint without providing all required backing.
15. admin cannot withdraw vault assets through any exposed instruction.
16. mint pause blocks minting.
17. mint pause does not block in-kind redemption.
18. tiny requests that round to zero fail safely.
19. large values do not overflow or wrap.
20. unsolicited direct vault donations are tested and documented.

## Phase C — Invariant/property testing
Add property tests or fuzz-like randomized tests where practical:
- After every successful mint, each pre-existing holder's proportional economic claim must not decrease because of rounding.
- Mint then immediately redeem the same newly minted amount; any rounding residue must favor the vault, never the minter.
- Total supply changes only by authorized mint/burn paths.
- For every normal redemption, each output is <= exact mathematical pro-rata entitlement.
- For every normal mint, each required input is >= exact mathematical pro-rata requirement.

## Phase D — Donation/griefing decision
Because SPL token accounts can receive unsolicited transfers, test this scenario:
1. finalize genesis.
2. attacker transfers a large amount of only one constituent directly to its vault.
3. observe future `mint_in_kind` requirements and redemption results.

Document whether V1 should:
- deliberately treat donations as backing and accept ratio distortion,
- track accounted balances separately,
- introduce a surplus/donation accounting mechanism,
- or use another minimal mitigation.

Do not implement a complex fix without documenting tradeoffs first.

## Phase E — Deliverable
Create `docs/CODEX_REPORT.md` with:
- PASS/FAIL summary
- exact toolchain
- commands executed
- changed files
- test matrix results
- issues discovered and fixed
- donation/griefing analysis
- remaining risks
- recommendation: `NOT READY`, `READY FOR EXTERNAL AUDIT`, or `READY FOR NEXT DEV PHASE`

The expected end state of this task is **READY FOR EXTERNAL AUDIT**, not mainnet deployment.
