# 03 — Cold read of the spec (optional, before the flight)

Run in a fresh session on a different model from the one that will plan. It reads; it does not edit.

```text
Read docs/SPEC.md, docs/protocol.md and docs/scenarios.md in full. You are reviewing them as the input to an unattended build in which no human answers questions. Do not edit any file.

Report, in this order:

1. Contradictions: any place where two of the three files, or two sections of one file, cannot both be true. Quote both.

2. Ambiguities: any sentence a competent implementer could read two ways such that the two readings produce different bytes on the wire, a different rejection code, or a different lane state. For each, give both readings and say which one the scenarios imply, if any.

3. Protocol holes: walk every rule in protocol.md §6.1 against every scenario in scenarios.md. For each "Expect" line, name the rule that produces it. List any Expect line no rule produces, and any rule no scenario exercises.

4. Attacks: within the stated model (an adversary who obtains a classical private key some time after seeing the public key; an honest ordering service except in S12), look for a sequence of envelopes that gets a transaction accepted under a party's authority without that party's root or an unrevealed key. Consider: multi-party submissions where one authorization fails; a superseding delegation racing a pipelined submission; replay across lanes; Static-lane replay; quantum-day records moved earlier and later; a delegation whose window straddles the effective time. For each attempt say whether it works and why.

5. Unverifiable principles: any rule in SPEC.md section 3 that cannot be checked by the pattern or test it names, or whose pattern would miss an obvious way to break the rule.

6. Size: any task-sized piece of work the spec implies that would exceed about 400 lines of non-test code and has no natural split.

Be specific and brief. No praise, no summary of what the documents say.
```

Item 4 is worth reading even if you skip the rest. The pipelining leak in protocol §6.2 came out of exactly that kind of walk, and there may be another.
