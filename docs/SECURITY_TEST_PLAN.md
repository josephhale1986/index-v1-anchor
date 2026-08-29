# INDEX V1 Core Security Test Plan

## Acceptance gate
The core does not proceed to router/LP development until every Critical and High test passes.

| ID | Priority | Test | Expected result |
|---|---|---|---|
| S-01 | Critical | Arbitrary wallet attempts to mint INDEX | Fails |
| S-02 | Critical | Admin attempts to withdraw backing without burning owned INDEX | No exposed path exists |
| S-03 | Critical | Mint INDEX without all required backing | Fails atomically |
| S-04 | Critical | Genesis called twice | Fails |
| S-05 | Critical | Genesis called after finalization | Fails |
| S-06 | Critical | Finalization reversed/reset | Impossible |
| S-07 | Critical | Wrong constituent mint substituted | Account constraints fail |
| S-08 | Critical | Wrong INDEX mint substituted | Account constraints fail |
| S-09 | Critical | CPI signer seeds/authority mismatch | No unauthorized transfer/mint possible |
| S-10 | Critical | Full-supply redemption | Full vault returned, supply becomes zero |
| S-11 | High | Mint rounding | Always ceil |
| S-12 | High | Redeem rounding | Always floor |
| S-13 | High | Repeated tiny mint/redeem cycle | Cannot extract rounding profit |
| S-14 | High | u64/u128 near-limit math | Safe error; no wrap |
| S-15 | High | Mint pause | Mint blocked |
| S-16 | High | Redemption while mint paused | Still succeeds |
| S-17 | High | Direct vault donation of one constituent | Behavior documented; no theft |
| S-18 | High | Direct vault donation followed by mint | No under-collateralization |
| S-19 | High | Duplicate/aliased mutable accounts | Rejected or proven safe |
| S-20 | High | Transaction failure during backing transfer | Whole instruction atomic; no INDEX minted |
| S-21 | Medium | Zero amount genesis/mint/redeem | Fails |
| S-22 | Medium | Tiny mint rounds a constituent to zero | Fails |
| S-23 | Medium | Tiny redeem rounds a constituent to zero | Fails |
| S-24 | Medium | Event fields match actual transferred/minted amounts | Pass |
| S-25 | Medium | Config constituent IDs immutable after init | No mutation path exists |

## Economic invariants to assert
For vault balances `B_i`, supply `S`, and requested new shares `Q`:

```text
mint_required_i = ceil(Q * B_i / S)
redeem_out_i    = floor(Q * B_i / S)
```

For a successful mint, compare pre/post state and assert:

```text
post_vault_i / post_supply >= pre_vault_i / pre_supply
```

allowing for integer representation and using cross-multiplication rather than floating point.

For a redemption, the user must never receive more than the mathematical pro-rata amount of any backing constituent.

## Explicitly not claimed by this test plan
Passing this plan does not prove:
- economic soundness of the future USDC router,
- oracle correctness,
- Jupiter route safety,
- Meteora LP safety,
- mainnet token liquidity,
- regulatory compliance,
- absence of all smart-contract vulnerabilities.

External review remains required before meaningful mainnet value is deposited.
