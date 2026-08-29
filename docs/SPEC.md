# INDEX V1 Reference Specification

## Economic model

Retail allocation per 100 USDC of gross primary-mint demand:

- 50 USDC -> JitoSOL exposure
- 25 USDC -> HTTPS exposure
- 20 USDC -> HAIL exposure
- 5 USDC -> Liquidity Fund

Therefore the backing-only target ratio is **50:25:20**, normalized to:

- JitoSOL: 52.6315789%
- HTTPS: 26.3157895%
- HAIL: 21.0526316%

The 5% Liquidity Fund is **not** backing for the buyer's INDEX.

## Mainnet constituent IDs

- JitoSOL mint: `J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn`
- HTTPS mint: `7sGdNQSvUGpahh6qyXB3g5gsdK9FAzZM299KyCXspump`
- HAIL mint: `CZV1Z24oDCDodMUA5saUfDy7T2kE7YxSid2JEbDopump`
- Solana USDC mint for the future router: `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`

Jito stake pool (mainnet): `Jito4APyf642JPZPx3hGc6WWJ8zPKtRbRs4P815Awbb`

## Founder genesis

Founder provides the initial JitoSOL, HTTPS, and HAIL backing. Genesis assets are a permanent contribution to backing; there is no founder-reimbursement mechanism.

Founder separately supplies the initial INDEX/USDC liquidity and permanently locks that LP position. Future protocol-owned liquidity is additive.

## Core invariants

1. **Backing first, mint second.** New INDEX can only be minted after the corresponding backing quantities are transferred into vaults.
2. **Pro-rata ownership.** A holder owning x% of INDEX supply can redeem approximately x% of each vault balance, subject only to integer rounding.
3. **No oracle dependency for solvency.** `mint_in_kind` uses current vault token quantities / current INDEX supply, and `redeem_in_kind` uses the reverse formula.
4. **Admin cannot withdraw backing.** V1 exposes no arbitrary vault-withdraw instruction.
5. **Redemption remains available when minting is paused.** Emergency controls can stop new supply but not ordinary pro-rata exit.
6. **Genesis is irreversible.** `finalize_genesis` permanently closes the one-time founder genesis path.

## Mint formula

For requested INDEX base units Q, existing INDEX supply S, and backing-vault balance B_i:

`required_i = ceil(Q * B_i / S)`

The upward rounding prevents under-collateralization from integer truncation.

## Redemption formula

For burned INDEX base units Q:

`out_i = floor(Q * B_i / S)`

The downward rounding prevents repeated small redemptions from extracting more than their pro-rata entitlement.

## Retail router (Phase 2; separate program/service)

The core program does not accept USDC directly in V1. A router will:

1. Accept a gross USDC amount.
2. Reserve 5% in the Liquidity Fund.
3. Use the remaining 95% to acquire the exact current proportional basket needed by `mint_in_kind`.
4. Call `mint_in_kind` only after the three assets are available.
5. Return the resulting INDEX to the retail user.

A failed/slippage-excessive basket acquisition must not result in INDEX minting.

## $25 Liquidity Fund deployment

The Liquidity Fund accumulates USDC. Every full **25 USDC** is eligible for one deployment batch; any remainder stays in reserve.

A normal batch approximately:

1. Retains ~12.50 USDC for the quote side.
2. Uses ~12.50 USDC to acquire the exact current proportional backing basket.
3. Deposits that basket into the core and mints the corresponding NAV amount of protocol-owned INDEX.
4. Adds the resulting INDEX + remaining USDC to protocol-owned INDEX/USDC liquidity.

The 25-USDC threshold is an eligibility threshold, not a forced trade. Deployment should wait if constituent slippage or INDEX/NAV conditions are outside risk limits.

## Market price vs NAV

- **NAV** is the marked value of backing divided by INDEX supply.
- **Market price** is the INDEX/USDC AMM price.
- Secondary-market swaps do not change backing or total INDEX supply.
- Primary minting expands backing and supply together.
- In-kind redemption contracts backing and supply together.
- Low-fee in-kind creation/redemption is the arbitrage valve that can pull market price toward NAV.

## JitoSOL yield

V1 core simply holds JitoSOL. Staking/MEV appreciation is embodied in JitoSOL's increasing SOL exchange rate, so no reward-claim instruction is required in the core ownership program.

Direct SOL -> JitoSOL stake-pool integration belongs in the retail router, not the core vault.

## Deliberately excluded from V1 core

- Pyth/Switchboard price feeds
- Jupiter swaps
- Jito stake-pool CPI
- Meteora CPI
- automatic rebalancing
- governance-driven constituent replacement
- arbitrary vault withdrawals
- admin minting

These can be added around the core only after the proportional ownership contract is tested/audited.
