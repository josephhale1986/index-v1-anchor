# INDEX Phase 2 Retail Router Specification

## 1. Purpose and status

Phase 2 adds a USDC-facing retail router around the verified INDEX V1 core. It does not replace, weaken, or modify the V1 ownership and solvency contract.

The V1 audit baseline is commit `048f9472576f96657684a9cb1e63694c8f16e43a`, annotated tag `v1-core-audit`. Phase 2 work belongs only on `phase2-retail-router`. Do not move, recreate, or retag the V1 baseline and do not edit V1 core behavior unless a documented interface blocker is found and separately approved.

This document is an implementation specification, not an authorization to deploy or transact on mainnet.

## 2. Required retail behavior

For gross retail demand `G` denominated in USDC base units, the economic allocation is:

| Destination | Gross share | Basis points |
|---|---:|---:|
| JitoSOL acquisition | 50% | 5,000 |
| HTTPS acquisition | 25% | 2,500 |
| HAIL acquisition | 20% | 2,000 |
| Liquidity Fund reserve | 5% | 500 |
| Total | 100% | 10,000 |

The first three portions total 95% and are the buyer-backing budget. The router must acquire the three constituent tokens and pass them into the existing V1 `mint_in_kind` path before INDEX is minted. The 5% Liquidity Fund portion is not buyer backing and must never be counted as backing for the buyer's INDEX.

Integer allocation must be deterministic and conservative. Compute the 5% reserve with checked integer arithmetic, then define the backing budget as `G - reserve`. Any base-unit remainder created by percentage rounding must be assigned explicitly and tested; it must not silently increase INDEX output or disappear. The implementation report must state the chosen remainder rule. A recommended rule is to compute the first three gross allocations with floor division and assign their residual backing base units to the JitoSOL budget.

The 50/25/20 values are USDC acquisition budgets, not fixed token quantities and not an oracle-enforced V1 vault ratio. The V1 core remains quantity/pro-rata based. Before execution, the router must derive a candidate INDEX output and obtain executable routes whose resulting constituent quantities meet or exceed every amount that V1 will require for that output. If the current V1 vault proportions, available routes, or configured slippage limits make that impossible within the 95% backing budget, the retail mint fails atomically.

## 3. Program boundary

Implement the router as a separate Anchor program, with its own program ID, configuration account, authorities, USDC accounts, and tests. Do not grant it INDEX mint authority and do not add a direct mint instruction to V1.

The only allowed path from a successful retail operation to new INDEX supply is:

```text
retail user USDC
  -> bounded constituent acquisition
  -> router-controlled temporary JitoSOL/HTTPS/HAIL accounts
  -> CPI to V1 mint_in_kind
  -> V1 transfers backing into its immutable vaults
  -> V1 PDA mints INDEX
  -> retail user receives INDEX
```

The router may be the signing owner of temporary constituent accounts used in the CPI, but it must not own or control V1 vaults, the INDEX mint authority, or a general V1 withdrawal capability. Account constraints must bind the invoked core program, V1 config, INDEX mint, constituent mints, and three V1 vaults to the expected immutable addresses. A caller must not be able to substitute a counterfeit core program, config, mint, vault, token program, liquidity account, or swap adapter.

Do not add an arbitrary CPI facility, arbitrary remaining-account forwarding, user-selected executable program, administrator mint path, or generic token withdrawal instruction.

## 4. Quote and execution contract

Phase 2 must expose an explicit, testable quote/execution contract. Exact instruction names may follow repository conventions, but the executed retail mint must bind at least:

- gross USDC input or a strict maximum gross input;
- minimum INDEX output;
- per-constituent minimum token output or equivalent route-specific protection;
- maximum USDC input for each acquisition leg;
- a recent-slot or Unix-timestamp deadline;
- the expected V1 config and INDEX mint;
- the exact approved swap/stake adapter identities and route data commitment;
- a nonce or other replay-safe intent identifier if signed off-chain quotes are introduced.

All arithmetic must use checked integer operations and a sufficiently wide intermediate type. Floating point is forbidden on-chain. Zero gross input, zero minimum output, zero constituent output, expired quotes, impossible rounding cases, overflows, and unsupported token decimals must fail with explicit errors.

Quote calculation off-chain may use market data, but V1 solvency may not depend on an oracle. Any quote, oracle, aggregator, or DEX result is only an execution constraint for the router. It cannot authorize INDEX minting and cannot override V1's own quantity calculation.

Immediately before the V1 CPI, the router must confirm that the temporary constituent balances can satisfy the amounts V1 will calculate from current vault balances and supply. The V1 instruction is the final authority: if its required quantities differ or any account constraint fails, the entire retail transaction fails.

## 5. Slippage and route controls

Every constituent acquisition leg must have bounded input and bounded output. The user must be protected by both a minimum final INDEX amount and route-level slippage constraints. A global tolerance alone is insufficient if one constituent leg can be starved while another overperforms.

Required behavior:

1. Validate the deadline before any CPI.
2. Validate that each route uses an allowlisted adapter/program and the intended input/output mint pair.
3. Cap each leg's USDC spend at its committed maximum.
4. Transfer each exact USDC leg budget from the user inside the router; do not forward the user signer or user USDC account to an adapter.
5. Authenticate every adapter CPI with a router PDA signer, and enforce each leg's minimum constituent output using post-CPI token-balance deltas, not untrusted return data alone.
6. Reject fee-on-transfer, transfer-hook, Token-2022, or other extension behavior unless explicitly supported, threat-modeled, and tested. Initial scope should use the legacy SPL Token program.
7. Calculate the exact V1-required basket from fresh accounts in the same transaction.
8. CPI to `mint_in_kind` only after all three legs satisfy constraints.
9. Confirm the user's INDEX balance delta is at least `min_index_out`.
10. Leave no user-owned value stranded in router custody. Return defined residuals in the same transaction or use a narrowly scoped, user-attributed claim design with tests. Prefer same-transaction returns.

An administrator may pause new retail mints. Pause authority must not create a withdrawal or mint capability and must not affect V1 in-kind redemption.

## 6. Atomic failure semantics

One retail mint is one atomic Solana transaction/instruction flow. If any validation, acquisition leg, balance-delta check, Liquidity Fund transfer, V1 CPI, or final output check fails, all state and token movements from that retail mint must roll back.

In particular, failure must leave:

- no new INDEX supply;
- no net change to V1 vault balances;
- no net Liquidity Fund credit;
- no net USDC or constituent loss for the user, except transaction fees charged by the network;
- no partial router accounting update;
- no reusable stale authorization.

Do not implement a multi-transaction workflow that takes custody first and promises to finish later in Phase 2.

## 7. Liquidity Fund accounting

The router reserves 5% of every successful gross retail mint in a dedicated USDC token account controlled by a router PDA. The account must be bound to the canonical USDC mint configured at initialization. On mainnet that intended mint is `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`; local tests must use a local six-decimal mock mint.

The Phase 2 threshold is accounting only:

```text
threshold = 25_000_000 USDC base units  // $25 at six decimals
eligible_batches = accounted_undeployed_usdc / threshold
remainder = accounted_undeployed_usdc % threshold
```

Crossing the threshold emits an auditable event or updates explicit accounting so clients can observe eligibility. It must not trigger a Meteora CPI, create an LP position, swap reserve funds, mint protocol-owned INDEX, or transfer funds to an external manager.

Track accounted successful retail contributions separately from raw token-account balance if direct unsolicited USDC transfers could otherwise create false eligibility. Define and test reconciliation behavior. No one may withdraw, deploy, sweep, or reclassify Liquidity Fund USDC in Phase 2 through a general-purpose instruction. Any future deployment mechanism requires a separate specification, security review, and upgrade.

## 8. Configuration and authority

Initialization must be signed by the administrator already bound in the canonical V1 config and must bind, at minimum:

- canonical legacy SPL USDC mint and expected decimals;
- verified V1 core program ID and V1 config PDA;
- verified INDEX mint and three constituent mints/vaults;
- router PDA authorities and Liquidity Fund account;
- narrowly defined pause authority;
- allowlisted acquisition adapters/programs, if real adapters are included.

Prefer immutable economic weights and immutable V1 bindings. If upgradeability or adapter rotation is retained, document the trust model, require narrowly scoped authority, emit events, and test unauthorized and malformed updates. No configuration update may change the meaning of already-custodied funds or create a path around V1.

Never commit keypairs, seed phrases, RPC credentials, private URLs, or API keys.

## 9. External integrations and local testability

Production swaps may eventually use Jupiter-compatible instructions and JitoSOL may use a swap or Jito stake-pool route. Phase 2 implementation must isolate each integration behind a narrow adapter boundary and validate program IDs, mints, account ownership, and balance deltas.

Local-validator acceptance tests must not rely on mainnet liquidity, public RPC, live Jupiter, live Jito, real token mints, Meteora, or an oracle. Use deterministic local mock programs/pools that can simulate successful fills, adverse slippage, wrong mints, partial-looking CPIs followed by failure, and malicious return data.

Meteora LP deployment is explicitly out of scope.

## 10. Events and observability

Emit events sufficient to reconcile each successful retail mint without trusting off-chain quote data. Include the user, gross USDC, actual per-leg USDC spent, Liquidity Fund contribution, actual constituent amounts passed to V1, INDEX received, and post-operation accounted Liquidity Fund balance or eligible-batch count. Emit pause/configuration events for every permitted administrative change.

Events are not a substitute for account constraints or balance checks.

## 11. Deliverables and completion gate

Phase 2 is complete only when the implementation:

- preserves the V1 program and `v1-core-audit` tag;
- builds on the repository's pinned compatible toolchain;
- passes formatting, Rust tests, economic/unit tests, and all local-validator tests;
- satisfies every Critical and High case in `PHASE2_SECURITY_TEST_PLAN.md`;
- includes regression coverage for every discovered security defect;
- documents exact commands, versions, changed files, test results, unresolved risks, and adapter trust assumptions in `docs/PHASE2_CODEX_REPORT.md`;
- contains no Meteora or automatic Liquidity Fund deployment;
- performs no devnet or mainnet deployment or transaction.

External security review remains required before real funds or deployment.
