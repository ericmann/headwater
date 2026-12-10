# Design rationale

This page records the decisions a reader would otherwise question, each with the alternative that was rejected and why, the protocol section that fixes the rule and the scenario or test that shows it. It explains choices made in `PROTO §3` (algorithms), `PROTO §4.2` (delegations), `PROTO §6.1` and `PROTO §6.2` (submission rules and pipelining), `PROTO §9` (quantum day), `PROTO §10` (contracts), `PROTO §12` (genesis), `PROTO §14.2` (domain links) and `PROTO §15` (reassignment). It states no rule: where a rule is named, `docs/protocol.md` is the text that fixes it, and where the page gives a reason, the reason is the design's, not the protocol's.

## A link is consumed when it is sequenced, whatever the outcome

- Decision: once a submission that reveals a matching key is sequenced, the link is spent (`uses` increases and, on a `Chain` lane, the open commitment advances), and nothing later in the validation undoes it. `PROTO §6.1`, rule 7, and the closing paragraph of that section.
- Rejected alternative: consume the link only when the whole submission is accepted, so that a failed business transaction leaves the lane as it was.
- Why: a sequenced submission has put its public key in the log. That key is public from then on, so a link that stayed open after a rejection would leave a revealed key in force. Consuming on sequencing keeps a revealed key unusable whatever happens to the transaction it carried.
- Shown by: `rule_6_1_07_link_consumed_and_commitment_advances` in `crates/hw-ledger/tests/submission_link.rs`; `rule_6_1_11_keeps_link_consumed` in `crates/hw-ledger/tests/quantum_day_rules.rs`; scenario S2, where a resubmission and a reuse of the first key are both rejected with `E_COMMITMENT_MISMATCH`.

## A matching key with a bad signature closes the lane

- Decision: when a `Chain` authorization reveals a key that matches the open commitment but the signature does not verify, the submission is rejected with `E_BAD_SIGNATURE` and the lane becomes `Closed`. `PROTO §6.1`, rule 6. A `Static` lane is not closed.
- Rejected alternative: reject and leave the lane open, as for a mismatch (rule 5).
- Why: the key matched the commitment, so it is now public in the log, and the next valid signature under it could be forged by anyone who derives the private key. The lane cannot safely continue. A mismatch reveals nothing that matters to the lane, so rule 5 leaves it unchanged. A `Static` key is not single-use, so its public half was never hidden.
- Shown by: `rule_6_1_06_bad_signature_closes_chain_lane` and `rule_6_1_06_bad_signature_does_not_close_static_lane` in `crates/hw-ledger/tests/submission_link.rs`; `rule_6_1_05_commitment_mismatch_leaves_lane_unchanged` in the same file.

## There is no grace policy at the cutover

- Decision: a classical authorization is rejected with `E_QUANTUM_DAY` from the effective record time and accepted before it, with nothing in between. `PROTO §9`, rule 11 of `PROTO §6.1`.
- Rejected alternative: a grace period after the effective time in which classical submissions are still accepted, to let in-flight work drain.
- Why: the record time is assigned by the ordering service, not by the submitter, so a submission cannot claim to have been made before the cutover. Every submission falls on one side of the effective time, and the notice period before it is the only drain. A grace period would only extend the interval in which a classical key is trusted after the date that was set because it is no longer safe.
- Shown by: `rule_6_1_11_classical_lane_rejected_at_and_after_effective_time` and `rule_6_1_11_classical_lane_accepted_one_microsecond_before` in `crates/hw-ledger/tests/quantum_day_rules.rs`; scenario S8.

## The cutover is scheduled, movable while pending and permanent once effective

- Decision: governance schedules the quantum day in advance with a minimum notice (`quantum_day.min_notice_ms`). A later accepted record replaces a pending one, so the date can move earlier or later until it takes effect. After that it cannot be changed: a second record is rejected with `E_DUPLICATE`. `PROTO §9`.
- Rejected alternative: trigger the cutover when a break is detected.
- Why: detection comes after the break, so signatures would already have been forged by the time the switch happened. A scheduled date can be set ahead of the threat. It is movable while pending because the date is a judgment that may need correcting, and permanent once effective because a reopened classical window would be an invitation to the same attack.
- Shown by: `rule_9_pending_day_can_move_earlier_and_later` and `rule_9_effective_day_is_permanent_duplicate` in `crates/hw-ledger/tests/quantum_day.rs`; scenario S9.

## Governance is k individual signatures, counted

- Decision: a quantum-day record carries one separate ML-DSA-65 signature per approving member, and it is accepted when at least `governance.threshold` distinct genesis members signed validly (`E_GOVERNANCE` otherwise). `PROTO §9`, `PROTO §12`.
- Rejected alternative: a threshold or aggregate signature that proves k of n members approved with one object.
- Why: counting separate signatures needs no new cryptography and no coordinated key generation, and any verifier can see who approved. The same choice is made for treasuries (`PROTO §10`), where control by k of n parties needs no threshold signature (`C-09`, `C-10`).
- Shown by: `rule_9_threshold_of_distinct_valid_members`, `rule_9_one_member_alone_is_governance_failure` and `rule_9_same_member_twice_counts_once` in `crates/hw-ledger/tests/quantum_day.rs`; scenario S8 and scenario S10.

## A delegation names its domain

- Decision: a delegation carries the `domain` of the genesis it was signed for, and it is rejected with `E_WRONG_DOMAIN` unless that is this domain; the root signature covers the field. `PROTO §4.2`.
- Rejected alternative: a delegation without a domain field, valid wherever the party is registered.
- Why: the root signature is made rarely and is the expensive one. A delegation that did not name its domain could be replayed into a second ledger that holds the same party, so the domain is inside what the root signs and a lane cannot be carried elsewhere.
- Shown by: `rule_4_2_domain_must_match` in `crates/hw-ledger/tests/delegation.rs`; scenario S13.

## Contracts name parties and never keys

- Decision: the contract model of `PROTO §10` has signatories, observers and controllers that are parties. A contract does not hold a public key, a key hash or a delegation id. The contract-store digest, `state_digest`, is computed over active contracts only.
- Rejected alternative: contracts that name the key or the delegation that may act on them.
- Why: keys change on every use, lanes expire and the whole class of classical keys is replaced at the quantum day. A contract that named a key would have to be rewritten at each change. Because contracts name parties, the cutover changes no contract (`C-11`) and the digest is identical on either side of it.
- Shown by: `state_digest_ignores_lanes_and_parties` in `crates/hw-ledger/tests/state.rs`; `accepted_record_leaves_state_digest_unchanged` in `crates/hw-ledger/tests/quantum_day.rs`; scenario S8, which transfers the same contract id on a `Static` lane after the cutover.
- Interpretation: `PROTO §10` does not itself forbid a key inside the opaque `args` of a contract; the rule is a design decision that the built-in templates follow.

## The Merkle-tree delegation variant is not built

- Decision: each lane has its own delegation, signed once by the root (`PROTO §4.2`). A variant in which one root signature covers a tree of delegations was discussed and is not built.
- Rejected alternative: the Merkle-tree variant, in which a delegation carries a path from a signed root.
- Cost, as arithmetic and not as a measurement of a built system: from `docs/bench/RESULTS.md`, Measurement 9, the variant adds one hash per level of the tree to each delegation: 320 bytes at 10 levels, 512 bytes at 16 and 640 bytes at 20. For scale, the delegation in this design is 3457 bytes under an ML-DSA-65 root and 8004 bytes under an SLH-DSA-SHA2-128s root (`docs/bench/thresholds.toml`, keys `delegations.<scheme>.delegation_bytes`).
- Why: the root signature is verified once per lane and the lane state caches the result, so the signature is not the cost that matters per transaction; the variant adds bytes and a second structure to check, for no change in the rules.

## SLH-DSA is the default root

- Decision: the default party root is `slh-dsa-sha2-128s`; `ml-dsa-65` is the alternative (`algs.root`). `PROTO §3`.
- Rejected alternative: ML-DSA-65 as the default.
- Why: SLH-DSA is hash-based, so its security rests on the hash function and not on a lattice problem, and its public key is 32 bytes. That suits an identity that lives for years. The price is a signature of 7856 bytes and a signing time of 165000000 ns (`C-21`), against 3309 bytes and 1380000 ns for ML-DSA-65 (`C-23`). The root signs once per lane, so the signing time is paid rarely; verifying takes 158000 ns (`C-22`), once per delegation for each verifier.
- Shown by: `rule_4_2_root_signature_must_verify` in `crates/hw-ledger/tests/delegation.rs` for the check; the root algorithm is a configuration key, and tests use ML-DSA-65 roots except where SLH-DSA is the point.

## A restarted participant supersedes its open `Chain` lanes

- Decision: when a participant restarts, it issues a new delegation with `supersedes` set for each of its open `Chain` lanes. A `Static` lane is kept. `PROTO §6.2`, holder rule.
- Rejected alternative: resume each lane from its stored position.
- Why: a participant that stopped may have had submissions in flight. If an earlier one was never sequenced and a later one was, the later key is in the log and the validator cannot tell (`PROTO §6.2`). After a restart the participant cannot know which case holds, so it applies the holder rule to every open lane: stop using it and replace it.
- Shown by: `restart_supersedes_every_open_chain_lane` and `restart_keeps_open_static_lanes_usable` in `crates/hw-participant/tests/restart.rs`; `mismatch_stops_lane_and_issues_superseding_delegation` in `crates/hw-participant/tests/holder_rule.rs`.

## A contract in transit has no timeout

- Decision: a contract that has been unassigned stays in transit until the target decides. The source takes it back only on proof that the target refused it. `PROTO §15.3`, `PROTO §15.5`.
- Rejected alternative: the source reactivates the contract if no assign has been seen after a deadline.
- Why: a deadline would have to be compared with the target's record time, and no rule compares the clocks of two domains (`PROTO §7`). The source cannot tell an assign that never happened from one it has not heard of, so a timeout could leave the contract active on both. The price is that a contract can be stuck for as long as the target refuses the link or is unavailable.
- Shown by: scenario S21; `outcomes_are_unchanged_with_the_source_clock_shifted_by_a_year` in `crates/hw-ledger/tests/reassign_assign.rs`.

## A link points one way

- Decision: a link record says what one domain accepts from a peer, signed by that domain's governance alone. A move needs a link on each side. `PROTO §14.2`.
- Rejected alternative: one record, signed by both governances, that links two domains at once.
- Why: trusting a peer's ordering key is a decision each domain makes for itself, with its own members and its own record time. A joint record would need approvals of another domain's members to mean something here, and two domains would have to agree on when it took effect. With one-way links each side can also unlink or tighten its inbound policy without the other's consent.
- Shown by: scenario S14, where an assign is rejected with `E_UNKNOWN_DOMAIN` until the target links the source; `assign_step_1_unknown_peer` in `crates/hw-ledger/tests/reassign_assign.rs`.

## Evidence is verified inside `apply`

- Decision: `Assign` and `Reclaim` carry their evidence bundles in the command, and the ledger verifies them as part of applying it, with the function `hw evidence verify` calls. `PROTO §15.2`, `PROTO §15.3`.
- Rejected alternative: the participant or the ordering service checks the bundle first and submits a command that says it was checked.
- Why: every replica must reach the same outcome from the batch log alone. A check made outside `apply` would be trust in whoever made it. Carrying the bundle makes each envelope larger (`C-63`, `C-65`), and that is the cost of a proof anyone can repeat.
- Shown by: `assign_step_2_bad_attestation` in `crates/hw-ledger/tests/reassign_assign.rs`; `reclaim_step_2_bad_attestation` in `crates/hw-ledger/tests/reassign_reclaim.rs`; scenario S16.

## The participant journals before it submits

- Decision: the participant that moves a contract appends to a journal, and flushes it to disk, before each submission that its next step depends on. This is a property of this build, not of the protocol.
- Rejected alternative: keep the progress of a move in memory, or record a step after the ledger has answered.
- Why: between the unassign and the assign the contract is active nowhere, and a participant that forgot it was moving one would leave it there. Writing first means a restart finds every move that may have been sent. Sending a step twice is harmless, because the target decides a reassignment once (`PROTO §15.4`).
- Shown by: `journal_is_fsynced_before_each_submission_it_depends_on` in `crates/hw-participant/tests/reassign.rs`; `restart_resumes_and_the_assign_is_accepted_exactly_once` in `crates/hw-participant/tests/reassign_restart.rs`; scenario S17.

## An identifier names a role and a scheme

- Decision: each algorithm identifier is one row of the table in `PROTO §3`, a scheme in one role. `ml-dsa-65` is row 1 as a party root and row 11 as a `Static` lane, and each of the ordering and governance roles has rows of its own.
- Rejected alternative: one identifier per scheme, with the role implied by the field that holds it.
- Why: an identifier appears in hashed bytes, so the numbers are fixed once. A row per role lets a genesis list exactly what it accepts for each role, and lets the ledger ask whether a row is accepted without a second question about what it may be used for. A new row takes the next unused index and no existing index changes.
- Shown by: `every_row_has_its_protocol_role_and_sizes` in `crates/hw-types/tests/vocab.rs`.

## The genesis version is outside its bytes

- Decision: no field of a genesis says which version it is. Version 1 and version 2 are told apart by the route that serves them (`GET /v1/genesis` and `GET /v1/genesis2`), by the file name (`genesis.bin` and `genesis2.bin`) and by the hash tag of the domain id. `PROTO §12`.
- Rejected alternative: a version number as the first field of the record.
- Why: a version-1 genesis already has a domain id, which is the hash of its bytes. Adding a field would change those bytes and so the id of every domain already running.
- Shown by: `v1_genesis_keeps_its_bytes_and_domain_id` in `crates/hw-ledger/tests/version_freeze.rs`; `v2_id_differs_from_the_v1_id_of_the_same_shared_fields` in `crates/hw-ledger/tests/genesis2_vectors.rs`.

## A version-1 genesis keeps its quantum-day acceptance

- Decision: on a version-1 genesis a quantum-day record names both `p256` and `ed25519`, and any other list is `E_MALFORMED`. The per-algorithm conditions of `PROTO §9`, and so the sunset, apply on a version-2 genesis. This is a choice of this build.
- Rejected alternative: apply the per-algorithm conditions to a version-1 genesis too.
- Why: a domain that is already running was started under the earlier acceptance, and its batch log must replay to the same outcomes. A record that was rejected before and accepted now would change them.
- Shown by: `v1_record_naming_one_alg_is_e_malformed` in `crates/hw-ledger/tests/retirement.rs`; `batches_0_3_log_replays_to_its_committed_digests` in `crates/hw-ledger/tests/replay_0_3.rs`.

## An assign on a retired lane is refused and recorded

- Decision: this build refuses an `Assign` authorized on a lane whose algorithm is retired on the target, and records `Refused`, as it does for an effective quantum day. It is a reading of step 6 of `PROTO §15.2` that the protocol does not state.
- Rejected alternative: leave the assign to the other rules. `PROTO §6.1` exempts an `Assign` from rule 11, so it would be accepted while some other classical algorithm is still in service.
- Why: a retired algorithm should authorize nothing more on that domain. A bare rejection would leave the reassignment undecided, and the source could not safely take the contract back; recording the refusal lets it reclaim.
- Shown by: `rule_15_2_06_assign_on_a_retired_lane_is_refused_and_reclaimable` in `crates/hw-ledger/tests/reassign_assign.rs`.
