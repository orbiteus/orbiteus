#!/usr/bin/env python3
"""Validate the 2.0 docs tree (T00)."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"

REQUIRED = [
    DOCS / "README.md",
    DOCS / "pre-prompt.md",
    DOCS / "44-implementation-tracker.md",
    DOCS / "45-pqc.md",
    DOCS / "48-own-intelligence-and-staff-agents.md",
    DOCS / "49-intelligence-implementation.md",
    DOCS / "adr" / "0040-post-quantum-cryptography.md",
    DOCS / "adr" / "0042-staff-owned-agents.md",
    DOCS / "adr" / "0043-intelligence-ownership-plane.md",
    DOCS / "adr" / "0044-llm-egress-policy.md",
    DOCS / "32-implementation-plan.md",
    DOCS / "03-stack-and-versions.md",
    DOCS / "14-repository-layout.md",
    DOCS / "42-licenses.md",
    DOCS / "adr" / "README.md",
]


def main() -> int:
    missing = [p for p in REQUIRED if not p.is_file()]
    if missing:
        for p in missing:
            print(f"missing: {p.relative_to(ROOT)}", file=sys.stderr)
        return 1
    md = list(DOCS.glob("*.md"))
    if len(md) < 40:
        print(f"expected >= 40 chapter files, found {len(md)}", file=sys.stderr)
        return 1
    print(f"ok: {len(md)} docs/*.md")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
