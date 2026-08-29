# INDEX Phase 2 Codex Handoff

## Baseline

- Repository: `index-v1-anchor`
- Development branch: `phase2-retail-router`
- Preserved V1 tag: `v1-core-audit`
- V1 baseline commit: `048f9472576f96657684a9cb1e63694c8f16e43a`

These handoff files specify Phase 2 only. They do not modify or approve the verified V1 core for production.

## Files

1. `PHASE2_RETAIL_ROUTER_SPEC.md` — architecture, economics, security boundaries, atomicity, slippage, and Liquidity Fund requirements.
2. `PHASE2_SECURITY_TEST_PLAN.md` — mandatory unit, property, and local-validator acceptance matrix.
3. `PHASE2_CODEX_PROMPT.md` — the single prompt to copy/paste into Codex.

## How to use

1. Open a terminal at the repository root.
2. Confirm `git status --short --branch` shows `phase2-retail-router` and review any local changes.
3. Open `docs/PHASE2_CODEX_PROMPT.md`.
4. Copy only the text inside its fenced block and submit it to Codex.
5. Review `docs/PHASE2_CODEX_REPORT.md` and the complete test output before accepting implementation work.

Codex is instructed not to deploy, push, open a pull request, modify the V1 audit baseline, or begin Meteora/LP automation.
