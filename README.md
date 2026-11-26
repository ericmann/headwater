# Headwater bundle

Working name. Three things, kept separate on purpose.

- `docs/` goes into the new repository as-is: `SPEC.md` (what Kūkulu plans from), `protocol.md` (the normative protocol the spec cites), `scenarios.md` (the twelve demo scenarios), `NOTICE.txt`.
- `prompts/` stays out of the repository. Start with `prompts/README.md`.
- `blog/` stays out of the repository. Twelve shadow drafts and an index.

The design follows the white paper draft, with four changes that came out of writing the rules down. Each is worth a look before the flight:

1. **Pipelining leak** (protocol §6.2). A pipelined submission reveals a key the validator has not yet opened a commitment for. Mitigated on the holder side only.
2. **A bad signature closes the lane** (protocol §6.1 step 6). A key matching the open commitment is public once sequenced.
3. **No grace policy on quantum day** (protocol §9). Under record-time rules the field has nothing to decide.
4. **Byte accounting.** 129 bytes is key, signature and next commitment. A whole authorization also carries a party id and a delegation id, as it would in any mode.

Decisions made for you that you may want to overrule: Rust; native Rust templates and no contract language; one ordering node; the name; copyright in your own name in `NOTICE.txt`; SLH-DSA-SHA2-128s roots with an ML-DSA-65 fallback for demo speed.
