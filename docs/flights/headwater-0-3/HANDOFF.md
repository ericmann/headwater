# Handoff

- Branch: `build/2026-12-08`; base commit `22f2783`; head at handoff: `f716673`, followed by the commit that adds this file.
- Tasks: 74 total, 74 done, 0 blocked, 0 skipped.
- Blocked or skipped tasks: none.

## Closing runs (P4-15)

- `kukulu_verify` with no files: green.
- `./scripts/fresh-clone.sh` at `c8e8b38`: exit 0, 1461 s, last line `preflight: PASS` (bench, bench-check, tour and mutants skipped, as without `--bench` and `--full`). The last `--bench` run was at the end of Phase 3 (P3-11).
- CI: https://github.com/ericmann/headwater/actions/runs/48203578135 at `c8e8b38`, conclusion success. One dispatch used.

S1 to S12 goldens are identical to the merge base. `docs/spikes/daml-lf.md` is committed. Three earlier phase-end pushes failed on the SSH agent (P0-11, P1-15, P3-11); the push of P4-15 succeeded.

## The paper's title

A wording addendum in this run replaced the white paper's working title with the fixed title "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed" (in P1-05, commit `4f280d9`, folded in with the `Assign` work).

Files the title change touched:

- `README.md`
- `walkthrough/index.html`
- `docs/guide/14-white-paper-map.md`
- `crates/hw-cli/src/tour/build.rs`
- `crates/hw-cli/tests/readme.rs`
- `docs/flights/headwater-0-2/SPEC.md`
- `docs/flights/headwater-0-2/PLAN.md`
- `CHANGELOG.md` (calls the network "federated")

Later prose about the domain network says "federated" too (`README.md`, guide pages 14 and 17, the guide index and the glossary).

Case-insensitive search of tracked files for the word "contemporary" (`git grep -n -i -I contemporary`), run before this file was written: two hits, `NOTICE` line 9 and `docs/NOTICE.txt` line 9. No other file. This handoff itself now matches because it names the search term. `NOTICE` and `docs/NOTICE.txt` were not edited; they are updated separately in pull request 5. `CLAUDE.md` had no hit and was not edited.

## Interpretation choices

- P0-05: the decoder bounds evidence nesting at 4 (`canon::MAX_NESTING`, `CanonError::TooDeep`); `CanonError::BadBool`.
- P0-09: `bench.sh` gives each end-to-end mode and the lane sweep a fresh ledger (a file the task did not list).
- P1-05: assign step 6 also refuses a classical `Static` lane, which only `bench.allow_classical_static` can create.
- P1-11: delayed or re-signed network commands get a "delayed" fault record and are only held to at-most-once.
- P1-13: the soak alternates single and multi-domain by position, not by seed parity.
- P4-02: "federated" is defined once on page 17 (independently governed domains joined by chosen links, not federated Byzantine agreement); the flowchart shows the links `establish_links` records; link condition 4 states the genesis threshold as the code has it.
- P4-03: build-only behaviour is labelled as such (`E_UNKNOWN_TEMPLATE` between assign steps 2 and 3; classical `Static` lane refused at step 6).
- P4-04: the S19 diagram has no flow marker (not a required flow).
- P4-06: the by-hand compose commands on page 21 come from the compose file and `recovery.sh` and were not run in that task.
- P4-08: the ranking order of the new limitations on page 10 is a judgement.
- P4-09: page 14 keeps its five sentences and adds a separate section for "federated"; Canton is named only on page 15.
- P4-10: the compiler release tarball is pinned by version and SHA-256 inside a digest-pinned base image; the enum `Action` became `ProposedAction`/`IouTerms`; `Renew` takes `newExpiresAt`.
- P4-11: per-choice expression kinds follow the template package's own helper values; library values are counted only in the closure.
- P4-12: facts read from upstream source are marked unverified; "forms to implement" sums expression, update, pattern, builtin and literal forms.
- P4-13: the missing-figure failure applies to a run without file arguments; a label is any visible text and a word is a whitespace-separated token; the size test accepts only a narrow Mermaid subset.
- P4-14: the PNG is rendered again at a whole scale until it is 2000 pixels wide, and a narrower one fails; the image pin is read from `check-docs.sh`; the preflight row is skipped by `--quick` and `--no-docker`; the participant edges of `network-topology.mmd` became arrows labelled "follows".

The planner's readings of the specification are under "Spec issues" in `docs/PLAN.md`.

## Notes from the parallel streams

Guide stream (P4-02 to P4-09):

- Page 15 of the guide (`docs/guide/15-prior-art.md`) names a production ledger, Canton, because SPEC 6.10 requires crediting it, while the guide protocol and the reviewer checklist in `CLAUDE.md` otherwise forbid naming one. Canton is named on no other page. The owner decides whether the checklist should state the exception.
- The reassignment orchestrator never resends an assign rejected with a code other than `E_UNKNOWN_PARTY` (for example `E_UNKNOWN_DOMAIN` after a relink, as in S21), and asking for the same move again fails `NotActive`: the user must submit an `Assign` command by hand. Page 18 says so; no code changed.
- `docs/bench/RESULTS.md`'s accumulating section says "Machine: unknown" while claims C-78 and C-79 name an Apple M4 Max; page 20 follows the claims.
- P4-05 noted that page 07 lacked `Renew` and `Swap`; P4-07 added them.
- P4-08 ran `check-docs.sh` on pages 09, 11 and 13 only, because page 10 has no diagram; P4-09 ran it over all guide pages (29 blocks, 0 failed).

Daml-LF spike stream (P4-10 to P4-12):

- `damlc` 3.4.11 ran with no JVM and `--network none`; the DAR (417086 bytes) is reproducible on this host. x86_64 was not run.
- The SDK tarball (772 MB) is cached outside git (`DAML_SDK_CACHE`, default `out/daml-sdk-cache`).
- The main package is LF 2.2 (27 of 30 packages are 2.1). It uses `interned_expr` and `tapp` although the `.proto` comments say 2.dev only; the reader disables the prost recursion limit.
- Forms reached: 24 of 41 expression, 6 of 15 update, 8 of 8 pattern, 16 of 66 builtin, 2 of 6 literal. The compiler adds an `Archive` choice to every template. The 30 archive hashes were checked by a one-off script, not by the reader.
- A `--target=2.1` build reads with identical form counts. Estimate: 56 forms for the four templates, 112 with the standard library, 136 stable defined.
- Unverified by tooling: `daml_lf2.proto` changed by +41/-48/~37 fields between a 3.3 snapshot and 3.4.0-rc2, and the 3.5.0 snapshot tree carries no `daml_lf` protos. The Daml side of the authorization mapping is from model knowledge; no Daml ledger was run.
- Recommendation: settle protocol rules first (value encoding, template identity, fetch authorization, `Archive`, how `reassigners` and `amount` are declared), then a 56-form pure interpreter on `--target=2.1` with differential tests.

## Assumption keys

| Key | SPEC default | Current default | Tuned |
|---|---|---|---|
| `bench.reassign_count` | 200 | 400 | Yes, `docs/tuning/reassign-count.md`; SPEC section 5 now disagrees |
| `reassign.wait_ms` | 5000 | 5000 | Yes, kept, `docs/tuning/reassign-wait.md` |

`limits.max_record_bytes` is not marked as an assumption; it was measured and stays 65536 (`docs/tuning/record-bytes.md`). The SPEC 6.11 assumption that the Daml compiler runs without a JVM held.

## What a human must check

Every task of phases 0 to 3 is covered by `./scripts/preflight.sh`. Manual check: NOT VERIFIED (human) for what follows.

- Phase 3: the benchmark baselines are a mix of machines. The `e2e.*` and 0.3 keys of `docs/bench/thresholds.toml` come from this Apple M4 Max, while `[machine]` and older keys still name the earlier AMD host; claims C-21 to C-32 are still its values. A slower host may fail the `e2e.*` floor.
- Phase 4: the owner reads `docs/spikes/daml-lf.md`.
- Phase 4: look at the figures (`./scripts/figures.sh`, then `out/figures/`) before the white paper includes them. Layout is the renderer's, with its default pale fills; nothing in them carries meaning by colour.
- After pull request 5: repeat the "contemporary" search; it should find only this file and the flight's records.

## Codebase notes

- Never run the whole workspace test by hand in the foreground: it exceeds the limit; use `kukulu_verify`.
- The `honest-transcript` constraint also catches `&Outcome::Accepted` between two string literals on one line.
- Replaying the 0.2 fixture log uses `Config::default()`: changing a rule-feeding default breaks it.
- The benchmark key grammar lives twice, in `crates/hw-cli/src/benchkeys.rs` and `tour/check.rs`.
- Volumes of a profiled compose service are removed only by a `down` that names the profile; `recovery.sh` still leaves its two `*_transcripts` volumes.
- A test that commits must not use the host's commit signing (gpg failed one verify run).
- The pinned `mermaid-cli` draws an arrowhead on a plain `---` flowchart line, so the guide's diagrams that use it (page 17) render with arrows.
- The Claude Code safety check refuses a shell command containing `rm` on a bare variable path; write `"${var:?}"`.
- `CLAUDE.md`'s list of preflight steps does not include `figures`.

## For a reviewer

- `docs/protocol.md` is unchanged by the build. The new decision points are `crates/hw-ledger/src/links.rs` and `reassign.rs`; the orchestrator in `hw-participant` decides no validity.
- The orchestrator's no-resend behaviour above is the one place a user can be left with a contract in transit that needs a hand-built command.
- Cargo exits zero for a filter that matches nothing; use the form in `CLAUDE.md`.

## Round 1

Tasks: R1-01 done (75 of 75 done, none blocked). Head before finish: e7ccc40.

- R1-01 (test only, `crates/hw-participant/tests/reassign.rs`): pins the three orchestrator mechanics that mutants showed untested. Interpretation: no defect found, `reassign/mod.rs` is unchanged. The old replay test never made the orchestrator's own assign get `E_REPLAY`; a lost assign consumes its chain lane index, so another delivery has to come after a restart supersedes that lane. The refusal test restarts between sending and ordering so the assign goes out twice on the owner's Static lane.
- `kukulu_mutate` was not available to the implementer; the three named mutants were applied by hand and reverted, and each failed exactly its own test.
- `kukulu_verify` was green, including demo, smoke and recovery.
- Manual check: none; covered by `./scripts/preflight.sh`.
