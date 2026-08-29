# INDEX V1 Core Verification Report

Date: 2026-08-29

## Final status

**READY FOR EXTERNAL AUDIT**

The V1 core compiles for SBF, deploys to an isolated local validator, and passes the complete required unit/property and integration/security suite. This status is not approval for mainnet deployment or meaningful deposits. An independent audit remains required.

## Summary

- Formatting: PASS
- Rust unit/property tests: PASS, 8/8
- Anchor SBF build: PASS
- Legacy Solana local-validator integration/security tests: PASS, 19/19
- Economic simulation: PASS
- Critical acceptance tests S-01 through S-10: PASS
- High acceptance tests S-11 through S-20: PASS
- Medium acceptance tests S-21 through S-25: PASS
- Router, DEX, stake-pool, oracle, LP automation, rebalancing, and mainnet work: not implemented, as required

## Toolchain actually used

| Tool | Version |
|---|---|
| Rust compiler | `rustc 1.91.0 (f8297e351 2025-10-28)` |
| Cargo | `cargo 1.91.0 (ea2d97820 2025-10-10)` |
| Solana CLI | `solana-cli 3.1.10 (src:7bc9c805; feat:1620780344, client:Agave)` |
| Solana test validator | `solana-test-validator 3.1.10 (src:7bc9c805; feat:1620780344, client:Agave)` |
| Anchor CLI | `anchor-cli 1.1.2` |
| Anchor Rust crates | exactly `1.1.2` |
| Node.js | `v26.7.0` |
| npm | `11.19.0` |
| Python | `Python 3.12.3` |

Rust 1.89.0 was attempted first, matching the handoff minimum. Building the official Anchor CLI v1.1.2 tag failed because its locked dependency resolution selected `cargo-platform 0.3.3`, which requires Rust 1.91. Rust was therefore changed in a controlled manner to 1.91.0. Anchor 1.1.2 and Solana 3.1.10 remained pinned. The Solana SBF platform tools used their bundled `1.89.0-sbpf-solana-v1.52` compiler internally.

All task-specific toolchains and the temporary local test wallet were installed/generated under `/tmp`; no private key was added to the repository. No mainnet command or transaction was used.

## Commands executed

Environment prefixes below select the isolated toolchain used for verification:

```bash
export RUSTUP_HOME=/tmp/index-v1-rustup
export CARGO_HOME=/tmp/index-v1-cargo
export PATH=/tmp/index-v1-cargo/bin:/tmp/index-v1-solana/bin:/home/joe/.local/bin:/usr/bin:/bin
```

Version and baseline commands:

```bash
rustc --version
cargo --version
solana --version
solana-test-validator --version
anchor --version
node --version
npm --version
python3 --version
cargo fmt --all -- --check
cargo test --workspace
python3 tools/simulate.py
anchor build
```

Integration setup and final full run:

```bash
npm install
solana-keygen new --no-bip39-passphrase --silent --force \
  -o /tmp/index-v1-test-wallet.json
anchor test --validator legacy \
  --provider.wallet /tmp/index-v1-test-wallet.json
```

Anchor 1.1.2 defaults to Surfpool. `--validator legacy` was intentionally used to satisfy the requirement for a Solana local-validator integration suite and to run against Solana 3.1.10.

Final results:

```text
cargo fmt --all -- --check                         PASS
cargo test --workspace                             PASS (8 passed)
python3 tools/simulate.py                          PASS
anchor build                                       PASS
anchor test --validator legacy ...                 PASS (19 passed)
```

## Changes made

### Core program

1. Heap-boxed deserialized Anchor `Account` fields in the large genesis, mint, and redeem account contexts. The original SBF build reported frames of 7,872 bytes and 7,744 bytes, exceeding Solana's 4,096-byte stack offset and warning of undefined behavior. The boxed form builds without stack-offset diagnostics. This is an implementation/layout correction only; instruction accounts, addresses, constraints, CPIs, formulas, and economics are unchanged.
2. Added pairwise-distinct constraints for the JitoSOL, HTTPS, and HAIL mint accounts during initialization. The starter allowed two or three constituent roles to use the same mint, violating the intended immutable three-asset basket and weakening account-alias safety. Economic effect: initialization must now name three distinct SPL mints; valid intended deployments are unaffected.
3. Added the `DuplicateConstituentMint` program error.
4. Formatted the Rust source using the selected toolchain.
5. Synchronized the local development program ID in `declare_id!`, `Anchor.toml`, and the README with the generated local deploy keypair's public address. No deploy keypair is tracked.

### Tests and project support

1. Added exact Cargo and npm lockfiles.
2. Added `package.json` and the Anchor test script.
3. Added `tests/index_core.js`, a real SBF/local-validator suite using local mock constituent mints and SPL Token instructions.
4. Added unit/property-style coverage for near-limit checked math, ceiling/floor inequalities, non-dilution after mint, and mint-then-redeem residue direction.
5. Added `.gitignore` entries for generated targets, validator ledgers/logs, and Node dependencies.
6. Configured test RPC port 18899 to avoid collision with another local service on the default port.

## Security test matrix

| ID | Result | Evidence |
|---|---|---|
| S-01 | PASS | Direct SPL `mintTo` by an arbitrary wallet fails; INDEX mint authority is the INDEX PDA. |
| S-02 | PASS | Generated IDL exposes no withdrawal instruction; admin has no arbitrary backing transfer path. |
| S-03 | PASS | User lacking HAIL cannot mint; earlier constituent transfers roll back atomically and supply is unchanged. |
| S-04 | PASS | Second genesis call fails once INDEX supply exists. |
| S-05 | PASS | Genesis after finalization fails. |
| S-06 | PASS | Finalization succeeds once, remains true, and has no reset path. |
| S-07 | PASS | Wrong constituent mint and wrong-mint token accounts fail constraints. |
| S-08 | PASS | Wrong INDEX mint fails PDA/relationship constraints. |
| S-09 | PASS | INDEX and vault PDA signer seeds successfully authorize only intended CPIs; an external signer cannot substitute for either authority. |
| S-10 | PASS | Consolidated full supply redemption returns every unit in all three vaults, including donations, and leaves supply and vaults at zero. |
| S-11 | PASS | Exact and non-divisible on-chain mint cases match `ceil(Q*B/S)`; unit/property inequalities hold. |
| S-12 | PASS | Non-divisible redemption matches `floor(Q*B/S)`; unit/property inequalities hold. |
| S-13 | PASS | Tiny zero-output redemption fails; repeated mint/redeem cannot return more constituent units than deposited. |
| S-14 | PASS | u128 intermediates and u64 conversion are checked; near-limit unit cases pass; u64-max on-chain mint fails without state change. |
| S-15 | PASS | Admin pause blocks minting. |
| S-16 | PASS | Ordinary in-kind redemption succeeds while minting is paused. |
| S-17 | PASS | Direct transfers into each vault succeed as SPL permits; donated balances become backing and remain redeemable pro rata. |
| S-18 | PASS | Mint after a large one-sided JitoSOL donation requires the increased ceiling-rounded JitoSOL amount; no under-collateralized mint occurs. |
| S-19 | PASS | Pairwise constituent-mint aliases are rejected; duplicated mutable vault accounts fail PDA constraints; wrong user-token alias fails mint constraints. |
| S-20 | PASS | Failure on the third backing transfer rolls back the first two transfers and creates no INDEX. |
| S-21 | PASS | Zero genesis fields, zero mint, and zero redeem all fail. |
| S-22 | PASS | A mint requiring zero of a constituent is rejected by program checks; normal positive-balance ceiling math cannot round a positive product to zero. |
| S-23 | PASS | Tiny redemption that floors any constituent output to zero fails atomically. |
| S-24 | PASS | Genesis, mint, and redeem event amounts are parsed from transaction logs and match actual balance/supply changes. |
| S-25 | PASS | Stored constituent IDs match initialization and the IDL exposes no mutation instruction. |

## Mandatory security questions

- Unauthorized mint: no. The INDEX mint's authority is the `index-mint` PDA itself. Only `genesis_deposit` and `mint_in_kind` invoke `mint_to`, both after their required checks and transfers. An arbitrary SPL mint attempt fails because a wallet cannot sign as the PDA.
- Admin/founder backing withdrawal: no exposed path exists. Admin can finalize genesis and change mint pause only. Admin can redeem only by burning INDEX from an admin-owned token account under the same public redemption rules.
- Repeated or post-finalization genesis: both fail. Supply must be zero and `genesis_finalized` must be false.
- Mint before finalization: fails.
- Redemption while paused: succeeds.
- Anchor 1.1.x CPI authorities/seeds: verified on the deployed SBF program. INDEX uses `[b"index-mint", bump]`; vaults use `[vault seed, config key, bump]`; every source/destination mint and token authority is constrained.
- Rounding: mint is ceiling, redemption is floor. Exact, non-divisible, exhaustive small-domain property, and near-limit cases pass.
- Overflow/truncation: multiplication uses u128; addition and narrowing are checked; SPL Token rejects supply overflow; u64-max execution fails atomically.
- Full-supply redemption: returns full vault balances and reduces supply to zero.
- Tiny requests: zero amounts fail; a redemption with any zero-rounded constituent fails atomically; no rounding-profit cycle was observed or permitted by the math properties.
- Token substitution: has-one, PDA seed, token mint, token authority, and distinct-constituent constraints reject tested substitutions.
- Account aliasing: intended distinct roles cannot be aliased without failing the new pairwise mint constraints, PDA seeds, mint constraints, or authority constraints.

## Donation/griefing analysis and V1 treatment

SPL token accounts cannot reject ordinary incoming token transfers, so any wallet can donate directly to any backing vault without invoking the core program. Tests donated to all three vaults and made a large one-sided JitoSOL donation.

Observed behavior:

1. The program reads live vault balances, so every donation immediately becomes backing for all existing INDEX shares.
2. A one-sided donation distorts the basket's quantity ratio. Subsequent minters must deposit `ceil(Q * donated_vault_balance / S)` for that enlarged constituent, while the other requirements are based on their own balances.
3. This cannot create under-collateralized INDEX or let the donor withdraw the donation without owning and burning the corresponding pro-rata INDEX.
4. It can grief primary minting by making one constituent requirement unexpectedly large, expensive, illiquid, or above a router's configured slippage/capital limit. It benefits existing holders economically but can reduce mint availability.
5. Full-supply redemption proves donations are neither stranded nor admin-extractable: they are returned pro rata with all other backing.

Safest minimal V1 treatment: deliberately treat unsolicited transfers as backing and accept possible ratio distortion. Do not add accounted-balance or surplus-withdrawal machinery to this solvency-critical core in V1. Separate accounting would add state synchronization and a policy-controlled surplus path that could weaken the simple claim that every vault unit backs INDEX. The future router should always quote current live vault balances immediately before minting, enforce per-constituent maximum input/slippage limits, and fail atomically if a donation changes requirements beyond those limits. Operational monitoring should alert on large one-sided vault changes. A more complex donation policy should be separately specified and audited before any later version changes this behavior.

## Remaining risks and limitations

1. This is an internal verification suite, not an independent audit or formal proof.
2. One-sided donations remain a deliberate, documented mint-availability/economic-ratio griefing vector.
3. Anchor/Solana macros emit upstream `unexpected_cfgs` warnings under modern Rust. The final SBF build has no stack-offset error, but these warnings should be tracked against future pinned toolchain updates rather than hidden locally.
4. The npm installation reported transitive dependency advisories. These packages are local test tooling and are not linked into the SBF program, but the test dependency tree should be refreshed when Anchor compatibility permits.
5. The development program ID is not a mainnet deployment identity. No private deploy keypair is committed. Any later deployment must deliberately select its program keypair, synchronize the public ID, rebuild, rerun this suite, and undergo deployment review.
6. The suite does not claim router economics, oracle correctness, Jupiter/Jito/Meteora safety, LP safety, market liquidity, legal compliance, or mainnet readiness.
7. No router, price source, DEX, stake-pool CPI, automatic rebalancing, governance, or constituent replacement code exists in the core, as required.

## Audit recommendation

The V1 ownership core is **READY FOR EXTERNAL AUDIT**. It is not ready for mainnet deployment. Phase 2 router or Meteora work should not begin until directed separately and until the external review's core findings are resolved.
