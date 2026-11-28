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

## Survivors

One row for each mutant that was missed or timed out. `open` means no test kills it yet.

| File | Mutation | Status |
|---|---|---|
| crates/hw-ledger/src/hashes.rs | replace revocation_hash -> [u8; 32] with [0; 32] | open |
| crates/hw-ledger/src/hashes.rs | replace revocation_hash -> [u8; 32] with [1; 32] | open |
| crates/hw-ledger/src/hashes.rs | replace command_hash -> [u8; 32] with [0; 32] | open |
| crates/hw-ledger/src/hashes.rs | replace command_hash -> [u8; 32] with [1; 32] | open |
| crates/hw-ledger/src/hashes.rs | replace quantum_day_hash -> [u8; 32] with [0; 32] | open |
| crates/hw-ledger/src/hashes.rs | replace quantum_day_hash -> [u8; 32] with [1; 32] | open |
| crates/hw-ledger/src/hashes.rs | replace batch_hash -> [u8; 32] with [0; 32] | open |
| crates/hw-ledger/src/hashes.rs | replace batch_hash -> [u8; 32] with [1; 32] | open |
| crates/hw-ledger/src/merkle.rs | replace ^ with | in root_from_path | open |
| crates/hw-ledger/src/submission.rs | replace > with >= in structural_checks | open |
| crates/hw-types/src/canon.rs | replace <impl std::fmt::Display for CanonError>::fmt -> std::fmt::Result with Ok(Default::default()) | open |
| crates/hw-types/src/canon.rs | replace Writer::raw -> &mut Self with Box::leak(Box::new(Default::default())) | open |
| crates/hw-types/src/canon.rs | replace Writer::is_empty -> bool with true | open |
| crates/hw-types/src/canon.rs | replace Writer::is_empty -> bool with false | open |
| crates/hw-types/src/canon.rs | replace Writer::as_slice -> &[u8] with Vec::leak(Vec::new()) | open |
| crates/hw-types/src/canon.rs | replace Writer::as_slice -> &[u8] with Vec::leak(vec![0]) | open |
| crates/hw-types/src/canon.rs | replace Writer::as_slice -> &[u8] with Vec::leak(vec![1]) | open |
| crates/hw-types/src/canon.rs | replace Reader<'a>::max_len -> u32 with 0 | open |
| crates/hw-types/src/canon.rs | replace Reader<'a>::max_len -> u32 with 1 | open |
| crates/hw-types/src/canon.rs | replace > with >= in Reader<'a>::count | open |
| crates/hw-types/src/canon.rs | replace <impl Encode for str>::encode with () | open |
| crates/hw-ledger/src/merkle.rs | replace > with == in merkle_root | open |
| crates/hw-ledger/src/merkle.rs | replace > with >= in merkle_root | open |
| crates/hw-ledger/src/merkle.rs | replace > with >= in merkle_path | open |
| crates/hw-ledger/src/merkle.rs | replace > with >= in root_from_path | open |

## Killed by new tests

Mutants that a test written for them now kills. `./scripts/mutants.sh --check` re-runs
exactly these. The first four are the length guards of `crates/hw-types/src/canon.rs`
that 0.1 review fix R1-02 wrote two tests for; each was re-run with only that test
selected and was caught.

| File | Mutation | Test |
|---|---|---|
| crates/hw-types/src/canon.rs | replace > with == in Reader<'a>::count | length_prefix_above_max_is_too_long_even_when_input_fits |
| crates/hw-types/src/canon.rs | replace > with < in Reader<'a>::count | length_prefix_above_max_is_too_long_even_when_input_fits |
| crates/hw-types/src/canon.rs | replace > with == in decode_items | list_count_above_remaining_input_is_overrun |
| crates/hw-types/src/canon.rs | replace > with < in decode_items | list_count_above_remaining_input_is_overrun |

## Equivalent

Survivors that cannot change observable behaviour, each with the reason.

| File | Mutation | Reason |
|---|---|---|
