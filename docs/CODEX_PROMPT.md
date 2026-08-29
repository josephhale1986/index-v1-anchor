# Copy/Paste Prompt for Codex

Read `AGENTS.md`, `docs/SPEC.md`, `docs/CODEX_HANDOFF.md`, and `docs/SECURITY_TEST_PLAN.md` completely before changing code.

Your task is to take this INDEX V1 Anchor starter from an unverified starter implementation to a locally compiling, locally tested solvency-critical core suitable for external audit.

Requirements:
1. Inspect the entire repository first.
2. Record installed Rust, Cargo, Solana CLI, Anchor, Node, and Python versions.
3. Use the pinned Anchor 1.1.2 / compatible Solana 3.1.x toolchain unless concrete build evidence requires a controlled change.
4. Run formatting checks, Rust unit tests, `anchor build`, and an Anchor/local-validator integration suite.
5. Fix only compile, correctness, and security issues required by the V1 specification. Do not redesign the economics without first documenting why the current design violates an invariant.
6. Preserve these non-negotiable rules:
   - backing before minting;
   - PDA-only INDEX mint authority;
   - no arbitrary backing withdrawal;
   - irreversible genesis finalization;
   - proportional mint with ceiling rounding;
   - proportional redemption with floor rounding;
   - redemption remains available while minting is paused;
   - core solvency has no oracle/DEX dependency.
7. Add integration/security tests for every case in `docs/SECURITY_TEST_PLAN.md`.
8. Explicitly analyze unsolicited direct token transfers into each backing vault. Test whether donations can distort future mint requirements or otherwise grief the protocol, and document the safest minimal V1 treatment. Do not silently introduce complicated donation accounting.
9. Add regression tests for every security-relevant bug you fix.
10. Do not implement the USDC retail router, Jupiter integration, Jito stake-pool CPI, Meteora CPI, automatic rebalancing, or any mainnet deployment in this pass.
11. Never use real mainnet funds or private keys.
12. When all tests complete, create `docs/CODEX_REPORT.md` with exact commands, versions, modifications, test results, unresolved risks, donation/griefing analysis, and one final status: `NOT READY`, `READY FOR EXTERNAL AUDIT`, or `READY FOR NEXT DEV PHASE`.

Do the work directly in this repository. Do not merely describe how it could be done. Stop after the V1 core verification/report is complete and wait for the next instruction before starting Phase 2.
