# Contributing to Stellar PolarisPay

Thanks for taking the time to contribute. PolarisPay is an open-source
milestone-escrow protocol built on Stellar and Soroban, and contributions of
all sizes are welcome: bug reports, documentation fixes, tests, and protocol
improvements.

## Before you start

- Read the [architecture overview](docs/ARCHITECTURE.md) and the
  [security threat model](docs/SECURITY_THREAT_MODEL.md).
- For anything touching funds, authorization, storage layout, or public
  contract interfaces, open an issue first so the design can be discussed
  before code is written.
- Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md),
  never in a public issue.

## Development setup

Prerequisites:

- Rust (pinned by `rust-toolchain.toml`) with the `wasm32-unknown-unknown` target
- Node.js 20+
- Stellar CLI (only needed for deployment and testnet scripts)
- A Stellar wallet such as Freighter (only needed for the web client)

```bash
# Rust workspace: contract + backend
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# Contract only (fast feedback)
cargo test --package polaris-escrow

# Web client
cd web
npm ci
npm run typecheck
npm run lint
npm run build
```

## Project layout

| Path | Description |
| :--- | :--- |
| `contracts/polaris-escrow` | Soroban escrow contract (`#![no_std]`) |
| `backend` | Axum indexer/read API for dashboards |
| `web` | Next.js thin client |
| `scripts` | Testnet deployment and verification scripts |
| `docs` | Architecture, security, and transparency documentation |

## Change guidelines

### Contract changes

- Keep the contract `#![no_std]` and compatible with the Soroban SDK version
  pinned in the workspace `Cargo.toml`.
- Every state mutation must use checked arithmetic.
- Every escrow read/write must extend the relevant entry TTL.
- Add or update a test in `contracts/polaris-escrow/src/test.rs` that fails
  before your change and passes after it. Authorization failures, invalid
  state transitions, and rounding/overflow behaviour all deserve coverage.
- Do not introduce admin powers that can move escrowed funds. Admin is limited
  to pause/unpause and admin rotation.
- Public interface changes must be reflected in `interface.rs`, the backend,
  the web client, and the documentation in the same pull request.

### Backend changes

- Treat the chain as the source of truth. The backend is a read cache and
  indexer; it must never be able to authorize a transfer or approve a
  milestone on behalf of a user.
- Return consistent JSON errors using the shared `ApiError` type.
- New environment variables must be documented in `backend/.env.example` and
  the README.

### Web changes

- Keep the client thin: transaction signing and submission belong to the
  wallet, and authoritative state comes from the contract/backend.
- Do not add hardcoded demo data to production code paths. Demo fixtures must
  be clearly labelled and easy to disable.
- All interactive elements need keyboard access and an accessible name.

## Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<scope>): <summary>

Why the change is needed, not only what changed.
```

Common types: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`,
`ci`, `chore`, `security`.

Keep pull requests small and focused. A change that touches the contract, the
backend, and the UI should explain why coupling is unavoidable.

## Pull request checklist

- [ ] Tests added or updated and passing locally
- [ ] `cargo fmt` and `cargo clippy -D warnings` clean
- [ ] Web typecheck, lint, and production build pass
- [ ] Documentation updated (README, docs, and `.env.example`)
- [ ] No secrets, funded keys, or private endpoints committed
- [ ] Security impact considered and noted in the PR description

## Code of conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md). By
participating you agree to uphold it.
