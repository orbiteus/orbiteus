# ADR-0043: Intelligence ownership plane (kernel is not a trainer)

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-08
- **Deciders:** Product owner
- **Context tags:** AI, knowledge, evals, BYOK
- **Supersedes (2.0 line):** none
- **Does not supersede:** F9 provider enum; 35 knowledge layer; ADR-0033
  (no Python); ADR-0034 (do not invent frameworks)

## Context

Renting frontier tokens is easy and still right for the hardest work.
Owning intelligence means: improve on **our** data, run **where we
choose**, decide **when** the model changes, turn workflows into evals
and production failures into the next test set.

The failure mode is to build a training cluster inside `orbiteusd`
(CUDA, LoRA, job scheduler). That is not boring, not our substrate, and
not required to **own** the asset.

## Decision

1. The tenant’s intelligence asset is: canonical objects, knowledge,
   agent instructions, **redacted** run traces, confirm decisions, and
   **eval suites**. Spec: [48](../48-own-intelligence-and-staff-agents.md).
2. `orbiteusd` **does not** train, fine-tune, or host GPU workers.
3. Where the model runs is a **credential**: cloud lab, private
   OpenAI-compatible (vLLM), or local Ollama (already in F9).
4. Improvement loop in-kernel: eval cases (including `from_run` and
   rejected confirms), eval runner (read-only / mock tools), JSONL
   **export** for an external trainer, then **import** by pointing a
   new credential at the resulting server.
5. Frontier rental stays first-class (BYOK). Specialized models are
   “the same loop, different `base_url`”.
6. No marketplace of weights. No second Python training process.

## Consequences

- T45 evals, T47 export, Connect copy explains “own vs rent”.
- Swapping models is an admin credential change gated by eval pass rate
  (operational, not a kernel hard-stop in v1 of evals).
- Customers who need LoRA use their own cluster; Orbiteus remains the
  governed data and agent plane.
