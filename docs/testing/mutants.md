# Mutation testing

`./scripts/mutants.sh` mutates the pure crates with `cargo-mutants` and runs the tests
of `hw-types`, `hw-contracts`, `hw-ledger` and `hw-crypto` against every mutant. This
file records the last pass, every mutant it left alive, and the mutants a test
written afterwards now kills. `./scripts/mutants.sh --check` re-runs the mutants in the
last table below and fails if any of them is no longer caught.

## Run

| | |
|---|---|
| Date | 2026-11-27 to 2026-11-28 (UTC), the pass that counts started 23:20 and ended 01:34 |
| Commit | `ea18055` (the commit the pass ran on; this file was added on top of it) |
| cargo-mutants | 27.1.0 |
| Command | `MUTANTS_SCOPE=restricted MUTANTS_JOBS=3 ./scripts/mutants.sh`, which runs `cargo mutants --timeout 120 --jobs 3 -o out/mutants -f 'crates/hw-ledger/src/**/*.rs' -f crates/hw-types/src/canon.rs --test-package hw-types --test-package hw-contracts --test-package hw-ledger --test-package hw-crypto` |
| Jobs | 3 |
| Per-mutant timeout | 120 seconds |
| Wall time | 2 hours 13 minutes |
| Scope | restricted: all of `hw-ledger`, and `hw-types/src/canon.rs` |

Why restricted (SPEC 9 question 2). The full scope generates 682 mutants (`hw-types` 294,
`hw-ledger` 233, `hw-contracts` 152, `lane_key.rs` 3). A full pass was started first;
after 18 minutes it had finished 48 mutants, all in `hw-contracts`, which projects to
about 4.2 hours on this machine (three jobs, load average near 40), above the four-hour
limit. It was stopped and the restricted scope was run instead. `hw-contracts`, the rest
of `hw-types` and `lane_key.rs` were not mutated in this pass.

## Totals

| Package | Generated | Caught | Missed | Timeout | Unviable |
|---|---|---|---|---|---|
| `hw-ledger` | 233 | 192 | 10 | 4 | 27 |
| `hw-types` (`canon.rs` only) | 95 | 79 | 11 | 0 | 5 |
| Total | 328 | 271 | 21 | 4 | 32 |

Of the 25 mutants that were missed or timed out: 20 are killed by a new test (11 in
`hw-types`, 9 in `hw-ledger`), 5 are equivalent (1 missed, 4 timeouts that are loops that
cannot end), 0 are open. Together with the 4 mutants that 0.1 review fix R1-02 killed,
the table below lists 24 mutants for `--check`.

## Survivors

One row for each mutant that was missed or timed out and has not been dealt with. The
pass left 25; each is now either killed by a new test or classified equivalent, so the
table is empty. `hw-contracts`, the rest of `hw-types` and `lane_key.rs` were outside the
restricted scope, so they have no row here: they were not examined, not found clean.

| File | Mutation | Status |
|---|---|---|

## Killed by new tests

Mutants that a test written for them now kills. `./scripts/mutants.sh --check` re-runs
exactly these. The first four are the length guards of `crates/hw-types/src/canon.rs`
that 0.1 review fix R1-02 wrote two tests for. The next eleven are the `canon.rs`
survivors of the pass, killed by the tests added in `crates/hw-types/tests/canon.rs`.
The last nine are the `hw-ledger` survivors, killed by `crates/hw-ledger/tests/hashes.rs`
and `crates/hw-ledger/tests/submission_link.rs`. `./scripts/mutants.sh --check` re-ran
every row and caught it.

| File | Mutation | Test |
|---|---|---|
| crates/hw-types/src/canon.rs | replace > with == in Reader<'a>::count | length_prefix_above_max_is_too_long_even_when_input_fits |
| crates/hw-types/src/canon.rs | replace > with < in Reader<'a>::count | length_prefix_above_max_is_too_long_even_when_input_fits |
| crates/hw-types/src/canon.rs | replace > with == in decode_items | list_count_above_remaining_input_is_overrun |
| crates/hw-types/src/canon.rs | replace > with < in decode_items | list_count_above_remaining_input_is_overrun |
| crates/hw-types/src/canon.rs | replace <impl std::fmt::Display for CanonError>::fmt -> std::fmt::Result with Ok(Default::default()) | canon_error_display_names_each_failure |
| crates/hw-types/src/canon.rs | replace Writer::raw -> &mut Self with Box::leak(Box::new(Default::default())) | writer_raw_appends_unprefixed_bytes |
| crates/hw-types/src/canon.rs | replace Writer::is_empty -> bool with true | writer_is_empty_tracks_its_content |
| crates/hw-types/src/canon.rs | replace Writer::is_empty -> bool with false | writer_is_empty_tracks_its_content |
| crates/hw-types/src/canon.rs | replace Writer::as_slice -> &[u8] with Vec::leak(Vec::new()) | writer_as_slice_is_what_was_written_so_far |
| crates/hw-types/src/canon.rs | replace Writer::as_slice -> &[u8] with Vec::leak(vec![0]) | writer_as_slice_is_what_was_written_so_far |
| crates/hw-types/src/canon.rs | replace Writer::as_slice -> &[u8] with Vec::leak(vec![1]) | writer_as_slice_is_what_was_written_so_far |
| crates/hw-types/src/canon.rs | replace Reader<'a>::max_len -> u32 with 0 | reader_reports_the_limit_it_was_given |
| crates/hw-types/src/canon.rs | replace Reader<'a>::max_len -> u32 with 1 | reader_reports_the_limit_it_was_given |
| crates/hw-types/src/canon.rs | replace > with >= in Reader<'a>::count | length_prefix_equal_to_max_is_allowed |
| crates/hw-types/src/canon.rs | replace <impl Encode for str>::encode with () | a_borrowed_str_encodes_like_a_string |
| crates/hw-ledger/src/hashes.rs | replace revocation_hash -> [u8; 32] with [0; 32] | revocation_hash_is_the_tagged_hash_of_its_signing_preimage |
| crates/hw-ledger/src/hashes.rs | replace revocation_hash -> [u8; 32] with [1; 32] | revocation_hash_is_the_tagged_hash_of_its_signing_preimage |
| crates/hw-ledger/src/hashes.rs | replace command_hash -> [u8; 32] with [0; 32] | command_hash_is_the_tagged_hash_of_its_canonical_bytes |
| crates/hw-ledger/src/hashes.rs | replace command_hash -> [u8; 32] with [1; 32] | command_hash_is_the_tagged_hash_of_its_canonical_bytes |
| crates/hw-ledger/src/hashes.rs | replace quantum_day_hash -> [u8; 32] with [0; 32] | quantum_day_hash_is_the_tagged_hash_of_its_signing_preimage |
| crates/hw-ledger/src/hashes.rs | replace quantum_day_hash -> [u8; 32] with [1; 32] | quantum_day_hash_is_the_tagged_hash_of_its_signing_preimage |
| crates/hw-ledger/src/hashes.rs | replace batch_hash -> [u8; 32] with [0; 32] | batch_hash_is_the_tagged_hash_of_its_header |
| crates/hw-ledger/src/hashes.rs | replace batch_hash -> [u8; 32] with [1; 32] | batch_hash_is_the_tagged_hash_of_its_header |
| crates/hw-ledger/src/submission.rs | replace > with >= in structural_checks | authorization_count_at_the_limit_is_not_malformed |
| crates/hw-contracts/src/swap.rs | replace <impl Template for Swap>::observers -> Result<BTreeSet<PartyId>, Reject> with Ok(BTreeSet::new()) | a_swap_has_no_observer_and_no_amount_and_refuses_other_bytes |
| crates/hw-contracts/src/swap.rs | replace <impl Template for Swap>::amount -> Result<Option<u64>, Reject> with Ok(None) | a_swap_has_no_observer_and_no_amount_and_refuses_other_bytes |
| crates/hw-contracts/src/swap.rs | replace <impl Template for Swap>::amount -> Result<Option<u64>, Reject> with Ok(Some(0)) | a_swap_has_no_observer_and_no_amount_and_refuses_other_bytes |
| crates/hw-contracts/src/swap.rs | replace <impl Template for Swap>::amount -> Result<Option<u64>, Reject> with Ok(Some(1)) | a_swap_has_no_observer_and_no_amount_and_refuses_other_bytes |
| crates/hw-contracts/src/swap.rs | replace <impl Template for Swap>::check_create -> Result<(), Reject> with Ok(()) | a_swap_has_no_observer_and_no_amount_and_refuses_other_bytes |
| crates/hw-ledger/src/reassign.rs | replace scope_of -> Option<(String, Option<u64>)> with Some((String::new(), None)) | unassign_by_a_lane_scoped_to_exactly_the_contract_is_accepted |
| crates/hw-ledger/src/reassign.rs | replace scope_of -> Option<(String, Option<u64>)> with Some((String::new(), Some(0))) | unassign_by_a_lane_scoped_to_exactly_the_contract_is_accepted |
| crates/hw-ledger/src/reassign.rs | replace scope_of -> Option<(String, Option<u64>)> with Some((String::new(), Some(1))) | unassign_by_a_lane_scoped_to_exactly_the_contract_is_accepted |
| crates/hw-ledger/src/reassign.rs | replace scope_of -> Option<(String, Option<u64>)> with Some(("xyzzy".into(), None)) | unassign_by_a_lane_scoped_to_exactly_the_contract_is_accepted |
| crates/hw-ledger/src/reassign.rs | replace scope_of -> Option<(String, Option<u64>)> with Some(("xyzzy".into(), Some(0))) | unassign_by_a_lane_scoped_to_exactly_the_contract_is_accepted |
| crates/hw-ledger/src/reassign.rs | replace scope_of -> Option<(String, Option<u64>)> with Some(("xyzzy".into(), Some(1))) | unassign_by_a_lane_scoped_to_exactly_the_contract_is_accepted |
| crates/hw-ledger/src/reassign.rs | replace && with || in post_quantum_here | assign_step_6_refuses_a_classical_static_lane |
| crates/hw-types/src/genesis.rs | replace <impl std::fmt::Display for ParamsError>::fmt -> std::fmt::Result with Ok(Default::default()) | params_errors_name_the_field |
| crates/hw-types/src/genesis.rs | replace == with != in DomainParams::accepts | accepts_decides_ordering_governance_and_seal_by_the_genesis_row |

## Equivalent

Survivors that cannot change observable behaviour, each with the reason.

| File | Mutation | Reason |
|---|---|---|
| crates/hw-ledger/src/merkle.rs | replace ^ with \| in root_from_path | `sib` is only compared with `n`; `idx` is always below `n`, so for an odd `idx` both `idx ^ 1` and `idx \| 1` are below `n`, and for an even `idx` they are the same number. |
| crates/hw-ledger/src/merkle.rs | replace > with == in merkle_root | The mutated loop never ends on a one-leaf tree (a one-node level maps to itself), so the first test that hashes a single leaf hangs and is killed by the timeout: the mutant is detected, not by an assertion. |
| crates/hw-ledger/src/merkle.rs | replace > with >= in merkle_root | A one-node level satisfies `>=` and maps to itself, so the loop cannot end; detected by the timeout. |
| crates/hw-ledger/src/merkle.rs | replace > with >= in merkle_path | The same loop that cannot end on a one-node level; detected by the timeout. |
| crates/hw-ledger/src/merkle.rs | replace > with >= in root_from_path | `n.div_ceil(2)` of 1 is 1, so the loop cannot end; detected by the timeout. |

## 0.3 pass

The code 0.3 added to the ledger and the contracts: all of `links.rs`, `reassign.rs` and
`swap.rs`, and the `reassigners`, `Renew` and `fetch` functions elsewhere in
`hw-contracts`.

| | |
|---|---|
| Date | 2026-12-08 |
| cargo-mutants | 27.1.0 |
| Command | `MUTANTS_SCOPE=reassign MUTANTS_JOBS=4 ./scripts/mutants.sh` |
| Mutants | 125 |
| Killed | 105 |
| Survived | 12 |
| Timeouts | 0 |
| Unviable | 8 |
| Wall time | 9 minutes 38 seconds |

All 12 survivors are killed by new tests and are listed under "Killed by new tests" above.
None is equivalent.

## 0.4 pass

The code 0.4 changed in the ledger and in the type crate: all of `quantum_day.rs`,
`identity.rs` and `links.rs`, the rule-11 and step-6 functions of `submission.rs` and
`reassign.rs`, `genesis_state_params` in `state.rs`, and the `DomainParams` conversions
and `Genesis2` helpers of `hw-types/src/genesis.rs`.

| | |
|---|---|
| Date | 2026-12-09 |
| cargo-mutants | 27.1.0 |
| Command | `MUTANTS_SCOPE=algorithms MUTANTS_JOBS=4 ./scripts/mutants.sh` |
| Mutants | 123 |
| Killed | 99 |
| Survived | 3 |
| Timeouts | 0 |
| Unviable | 21 |
| Wall time | 11 minutes |

The 3 survivors were the `Display` implementation of `ParamsError` and the `Governance`
and `Seal` arms of `DomainParams::accepts`. Each is killed by a new test in
`crates/hw-types/tests/genesis2.rs` and is listed under "Killed by new tests" above.
None is equivalent.
