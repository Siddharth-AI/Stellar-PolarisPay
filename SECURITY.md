# Security Policy

## Project status

Stellar PolarisPay is **experimental software**. The `polaris-escrow`
contract has not been audited by a third party and currently targets Stellar
Testnet. Do not use it to custody funds of real value.

The protocol design is documented in
[docs/SECURITY_THREAT_MODEL.md](docs/SECURITY_THREAT_MODEL.md). Known
implementation limitations are listed in
[docs/REAL_VS_MOCKED.md](docs/REAL_VS_MOCKED.md).

## Supported versions

| Version | Supported |
| :--- | :--- |
| `main` branch (pre-1.0) | Security fixes only |

There are no tagged releases yet. Only the current `main` branch receives
security patches.

## Reporting a vulnerability

**Do not open a public issue for a security vulnerability.**

Report privately using GitHub's
[Security Advisories](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing/privately-reporting-a-security-vulnerability)
feature for this repository, or contact the maintainers directly if you cannot
use GitHub.

Please include:

- A description of the issue and its impact
- Affected component (`contracts/`, `backend/`, `web/`, or `scripts/`)
- Reproduction steps or a proof-of-concept
- The commit or version you tested against
- Any mitigation you have identified

We aim to acknowledge reports within 72 hours and to coordinate disclosure
with you. Please give us reasonable time to ship a fix before publishing
details.

## Scope

In scope:

- Unauthorized release, theft, or freezing of escrowed funds
- Authorization bypass in `create_escrow`, `submit_milestone`,
  `approve_milestone`, `raise_dispute`, `resolve_dispute`,
  `claim_timeout_refund`, or admin functions
- Arithmetic errors, rounding leaks, or invariant violations in the contract
- Storage/TTL bugs that can make funds unclaimable
- Backend endpoints that allow unauthenticated state mutation or leak secrets
- Dependency vulnerabilities reachable from production code

Out of scope:

- Issues in testnet-only deployment scripts without a security impact
- Social engineering of maintainers
- Denial of service through the public Stellar RPC provider
- Findings that require a compromised administrator key
- Reports generated solely by automated scanners without a demonstrated impact

## Safe harbour

We will not pursue or support legal action against researchers who act in good
faith, avoid privacy violations and data destruction, and give us a reasonable
window to fix the issue before disclosure.
