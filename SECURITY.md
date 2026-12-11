# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in **Orbiteus**, report it
**privately** — do **not** open a public issue for undisclosed vulnerabilities.

Contact the product owner / maintainers on the private channel they publish
for security reports (not the public issue tracker).

## What to include

- Description of the vulnerability
- Steps to reproduce (or a minimal proof of concept)
- Affected components (e.g. `crates/`, `orbiteus-web/`, a module)
- Potential impact and your severity estimate
- Suggested fix (if you have one)

## What to expect

| Step | Timeline |
|------|----------|
| Acknowledgment | Within **48 hours** |
| Initial assessment | Within **7 days** |
| Fix timeline communicated | Within **14 days** |
| Patch | Depends on severity (**critical:** as fast as practical; **high:** target within **30 days**; **medium/low:** next reasonable release) |

We will keep you informed and credit you in release notes **unless you prefer to remain anonymous**.

## Scope

**In scope**

- Authentication and session management (cookies, CSRF, logout, session fixation)
- Authorization / privilege escalation
- Cross-tenant data leakage or tenant isolation bypasses
- Injection (SQL, XSS, command injection, unsafe deserialization)
- Cryptographic or secret-handling weaknesses
- Sensitive data in logs, errors, or API responses
- CSRF, SSRF, or other request forgery against the app or API
- Dependency issues with a demonstrated path against supported versions

**Out of scope**

- Automated scanner reports **without** a demonstrated exploit path
- Volume denial of service unless there is meaningful amplification
- Social engineering
- Third-party services not maintained in this repository
- Unsupported, EOL, or heavily modified forks

## Safe harbor

Good-faith research is treated as authorized. We will not pursue legal action
against researchers who avoid privacy violations and service disruption, report
privately, and allow reasonable time for a fix before public disclosure.

## Supported versions

Fixes apply to the **latest maintained release** on `main` and tagged releases
as appropriate. Older tags are not guaranteed backports unless maintainers
deem a vulnerability critical.

## Resources

- [`docs/09-security.md`](docs/09-security.md)
- [`docs/20-auth-sessions.md`](docs/20-auth-sessions.md)
- [`docs/21-rbac-engine.md`](docs/21-rbac-engine.md)
