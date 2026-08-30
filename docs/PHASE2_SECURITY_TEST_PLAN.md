# INDEX Phase 2 Retail Router Security and Test Plan

## Acceptance gate

All Critical and High cases must pass on an isolated local validator. A skipped, flaky, network-dependent, or assertion-free test is not a pass. V1 core tests must remain green.

## Security matrix

| ID | Priority | Test | Required result |
|---|---|---|---|
| R-01 | Critical | Router attempts to mint INDEX without V1 `mint_in_kind` | Impossible; no authority or exposed path |
| R-02 | Critical | Counterfeit V1 program/config/INDEX mint is supplied | Account validation fails |
| R-03 | Critical | Counterfeit constituent mint or V1 vault is supplied | Account validation fails |
| R-04 | Critical | One acquisition leg is absent or underfunded | Entire operation fails; no INDEX minted |
| R-05 | Critical | Acquisition legs succeed but V1 CPI fails | All swaps, transfers, reserve credit, and accounting roll back |
| R-06 | Critical | V1 CPI succeeds but final `min_index_out` check fails | Entire transaction rolls back, including V1 mint and vault deposits |
| R-07 | Critical | Malicious/unapproved executable program or adapter is supplied | Rejected before CPI |
| R-08 | Critical | Adapter reports success without transferring expected tokens | Balance-delta validation fails atomically |
| R-09 | Critical | Wrong input/output mint pair is embedded in route accounts | Rejected |
| R-10 | Critical | Arbitrary wallet or admin attempts Liquidity Fund withdrawal/sweep/deployment | No exposed path exists |
| R-11 | Critical | Threshold crossing attempts automatic Meteora/LP action | No such instruction or CPI exists |
| R-12 | Critical | Router/admin attempts to move V1 backing | No authority or exposed path exists |
| R-13 | Critical | Account aliasing duplicates USDC, reserve, temp, vault, or destination accounts | Rejected or proven harmless by explicit constraints/tests |
| R-14 | Critical | Token authority/signer seeds are substituted, or adapter receives user signer privileges | CPI/constraint failure; adapter receives only authenticated router-PDA signer privileges; no value or authority loss |
| R-15 | Critical | A failed retail mint changes INDEX supply or any V1 vault | No state change |
| R-16 | High | Exact 50/25/20/5 allocation on divisible input | Exact expected base-unit accounting |
| R-17 | High | Gross amount creates integer remainders | Documented deterministic rule; value conserved |
| R-18 | High | Inputs immediately below/at/above minimum viable amount | Safe explicit result; no zero-output mint |
| R-19 | High | Each acquisition leg exceeds max USDC input | Fails atomically |
| R-20 | High | Each acquisition leg returns below its minimum output | Fails atomically |
| R-21 | High | Aggregate quote passes but one constituent violates its bound | Fails; no cross-leg masking |
| R-22 | High | Final INDEX output is below user minimum | Fails atomically |
| R-23 | High | Expired deadline and boundary-slot/time deadline | Expired fails before CPI; boundary behavior deterministic |
| R-24 | High | V1 vault balances change between quote and execution | Fresh V1 requirement enforced; stale quote cannot underback mint |
| R-25 | High | V1 receives more stringent ceil-rounded requirements | Router supplies them or transaction fails; never underfunds |
| R-26 | High | Near-`u64::MAX` inputs and intermediate products | Checked error; no overflow, wrap, or truncation |
| R-27 | High | User lacks enough USDC or token approval | Atomic failure with no partial custody |
| R-28 | High | Retail mint is paused | New retail mint fails before external CPI |
| R-29 | High | Router pause is active while V1 holder redeems in kind | V1 redemption still succeeds |
| R-30 | High | Direct unsolicited USDC transfer to reserve | Raw balance does not create accounted contribution or false eligibility |
| R-31 | High | Successful mints cross one or multiple $25 thresholds | Accounted balance and eligible-batch count are exact; no deployment occurs |
| R-32 | High | Failed mint would have crossed threshold | Contribution/accounting rolls back |
| R-33 | High | Legacy SPL/Token-2022 program substitution | Unsupported token program/extensions rejected |
| R-34 | High | Replayed quote/intent, if signed quotes exist | Replay cannot spend user funds or mint twice |
| R-35 | High | Residual USDC or constituents after successful execution | Returned/accounted exactly; nothing becomes unowned router dust |
| R-36 | Medium | Zero gross input, zero min output, or zero constituent output | Explicit failure |
| R-37 | Medium | USDC mint has wrong decimals | Initialization/execution fails |
| R-38 | Medium | Unauthorized initialization, pause, or config change | Fails; singleton initialization is restricted to the V1 administrator |
| R-39 | Medium | Authorized pause/config change | Exact intended field changes; event matches state |
| R-40 | Medium | Retail event reconciliation | Event values equal token balance and supply deltas |
| R-41 | Medium | Two users transact sequentially and in reordered transactions | No balance/accounting attribution leak |
| R-42 | Medium | Temporary account belongs to another user/router instance | Rejected |
| R-43 | Medium | Direct constituent donation changes V1 ratios | Router obeys fresh V1 requirement; existing V1 behavior unchanged |
| R-44 | Medium | Full V1 regression suite | All existing V1 tests pass unchanged |

## Required test layers

### Pure arithmetic and property tests

Use integer-only reference functions and randomized/property-style coverage for:

- gross allocation conservation: backing budgets plus Liquidity Fund contribution equal gross input under the documented remainder rule;
- 5% contribution and 95% backing budget at boundary values;
- `eligible_batches = accounted / 25_000_000` and exact remainder;
- monotonicity: increasing gross input cannot reduce any configured budget absent a documented rounding boundary;
- checked conversion between `u64` token amounts and wider intermediates;
- per-leg maximum-spend/minimum-output enforcement;
- quote search for candidate INDEX output never requests less than V1 ceil-rounded requirements.

Include fixed vectors for 1 base unit, values around 20/100 divisibility, `24_999_999`, `25_000_000`, `25_000_001`, multiple thresholds, and near-limit values.

### Anchor/program unit tests

Test PDA derivation, signer seeds, config immutability, pause authority, supported token program, mint/owner/decimals constraints, serialization sizing, explicit errors, and event fields. Inspect the generated IDL to prove there is no router mint-authority, reserve withdrawal, arbitrary CPI, or LP-deployment instruction.

### Local-validator integration tests

Deploy the unchanged V1 core, the router, local legacy SPL token mints, and deterministic mock adapters/pools. Run actual token CPIs and router-to-V1 CPI. Tests must compare pre/post balances for user USDC, reserve USDC, temporary accounts, all V1 vaults, user INDEX, and total INDEX supply.

For every expected failure, assert all relevant pre/post values are identical. Merely checking for an error is insufficient.

Mock adapters must support controlled modes:

- exact successful fill;
- below-minimum output;
- excessive input request;
- wrong output mint;
- success return with no transfer;
- transfer followed by adapter error;
- malicious/unexpected return data.

No test may call a public RPC, mainnet mint, Jupiter, Jito, Meteora, or an oracle.

## Invariants to assert after every successful retail mint

1. `post_index_supply - pre_index_supply == user_index_received` unless the design documents an exact, separately owned output; protocol-owned output is out of scope in Phase 2.
2. Each V1 vault increase equals the corresponding amount accepted by V1 `mint_in_kind`.
3. All V1-required quantities were transferred before INDEX issuance within the same atomic call.
4. Accounted Liquidity Fund increase equals the successful mint's defined 5% contribution.
5. Raw reserve balance is at least accounted undeployed contributions; unsolicited transfers do not inflate accounted contributions.
6. The sum of actual per-leg USDC spending, Liquidity Fund contribution, and USDC returned to the user equals gross USDC collected, with no unexplained loss.
7. No router-controlled temporary balance remains unless explicitly attributed and recoverable by that user.
8. `eligible_batches` and remainder match the accounting-only $25 formula.

## Required failure-state snapshot

Create a reusable assertion helper that snapshots all solvency- and custody-relevant accounts before an expected failure and proves unchanged balances, supply, and router accounting afterward. Use it for R-04 through R-09, R-15, R-19 through R-27, R-32, and any new regression test.

## Review questions Codex must answer in the report

- Can any router, administrator, adapter, or user mint INDEX except through V1 `mint_in_kind`?
- Can any router instruction move V1 backing or Liquidity Fund USDC?
- Are executable program accounts and route mints bound, or can remaining accounts redirect value?
- Does the router trust quoted/returned amounts instead of verified token balance deltas?
- Can V1 state change between quote and execution cause underbacked minting? Why does V1 remain authoritative?
- Can a direct reserve donation create eligibility or an accounting claim?
- Can rounding route more than 5% away from buyer backing or lose base units?
- Are residual funds returned without a shared-account race or theft path?
- Does pausing the router leave V1 redemption unaffected?
- Is any oracle, price feed, DEX, or off-chain signer necessary for V1 solvency?
- What upgrade/configuration powers remain and what is their worst-case effect?

## Completion evidence

Write `docs/PHASE2_CODEX_REPORT.md` containing exact toolchain versions, commands, changed files, architecture, test counts, a row-by-row R-01 through R-44 result, discovered issues and regression tests, remaining trust assumptions, and one status:

- `NOT READY`
- `READY FOR EXTERNAL SECURITY REVIEW`

Do not claim mainnet readiness.
