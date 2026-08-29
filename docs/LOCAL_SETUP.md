# Local Development Setup

## Linux/macOS prerequisites
Use a machine suitable for the current Anchor/Solana toolchain.

Recommended target for this repo:
- Rust >= 1.89
- Solana CLI 3.1.x (3.1.10 is a known pairing)
- Anchor 1.1.2
- Node >= 20.18
- Python 3

## Check what is already installed

```bash
rustc --version || true
cargo --version || true
solana --version || true
anchor --version || true
node --version || true
python3 --version || true
```

## Anchor version manager
Install AVM from the official Anchor repository, not an unrelated crates.io package:

```bash
cargo install --git https://github.com/solana-foundation/anchor avm --force
avm install 1.1.2
avm use 1.1.2
anchor --version
```

## Repository preparation

```bash
unzip index-v1-anchor.zip
cd index-v1-anchor

git init
git add .
git commit -m "baseline: index v1 starter"
```

Using a Git repository also avoids Codex trusted-directory friction and gives you an easy rollback point.

## Sanity checks

```bash
python3 tools/simulate.py
cargo test --workspace
anchor build
```

## Start Codex
From the repository root:

```bash
codex
```

Codex should read the repository `AGENTS.md`. Give it the task in `docs/CODEX_HANDOFF.md`, or paste the short prompt from the README/Codex section.

## Safety
- Use localnet first.
- Do not insert seed phrases/private keys in prompts or files.
- Do not deploy this starter to mainnet.
- Do not send real JitoSOL, HTTPS, HAIL, USDC, or INDEX to development addresses.
