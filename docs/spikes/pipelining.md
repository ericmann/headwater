# Spike: can a validator detect or shrink the pipelining leak? (P4-12)

Status: question and measurements only. Nothing here is built. SPEC 9 question 6 asks this
flight to implement the holder rule, measure how often it fires, and record any idea for a
validator-side fix without attempting one.

## The question

`docs/protocol.md` section 6.2: a holder may keep up to `lane.pipeline_depth` submissions in
flight on one lane. Submission `i+1` reveals `pk_{i+1}` before the validator has opened
`c_{i+1}`. If submission `i` is not sequenced and `i+1` is, `i+1` is `E_COMMITMENT_MISMATCH`
and the lane is unchanged, but `pk_{i+1}` is now in the log, and `c_{i+1}` would become the
open commitment if `i` were sequenced later. Can the validator detect that, or can the window
between the leak and the superseding delegation be made smaller?

## What the holder rule costs, as measured

- Scenario S7 (400 creates over four lanes, one submission dropped): the participant stops
  the failed lane and the superseding delegation is sequenced about 250 ms after the first
  mismatch (250078, 249756 and 250339 microseconds in three `./scripts/demo.sh` runs of this
  flight, with a 50 ms batch interval). That span is the residual window for the dropped lane.
- `docs/tuning/lanes.md` (P2-11): at the default lane lifetime a party re-anchors about four
  times an hour, and with `max_sequencing_ms` at its default of 2000 a one-second pause in
  ordering caused no holder-rule re-anchors; at 500 it cost 32 commands to
  `E_MAX_SEQUENCING_TIME` and still no re-anchor.
- `docs/tuning/batching.md` (P4-10): no re-anchors in ten benchmark runs of ten seconds each
  at `lane.pipeline_depth` of 1, 8 and 32. The full run in `docs/bench/RESULTS.md` also saw
  none across lane counts from 1 to 16. Without a dropped or delayed submission the holder
  rule never fires, so these runs measure the cost of depth, not of the leak.
- Depth is the throughput lever: depth 1, which removes the leak entirely, gave 239.2
  transactions per second against 419.8 at depth 8 on `headwater-p256` (docs/tuning/batching.md).

## Ideas

Each is marked as not built.

1. **Detect the leak when `i` finally arrives (NOT BUILT).** The validator never sees
   `c_{i+1}` when `i+1` is rejected, but it does see `pk_{i+1}`, and `commit(pk_{i+1})` is
   exactly `c_{i+1}`. If the lane state kept the commitments of keys revealed by rejected
   mismatched submissions (a set bounded by `lane.pipeline_depth`), then when submission `i`
   is sequenced with a `c_next` that is in that set, the validator would know the next key is
   already public and could reject `i` or close the lane at once, so the window closes at the
   moment the leak would become dangerous instead of when the holder reacts. The state is
   deterministic, so replicas agree; the cost is lane state that grows with depth and a new
   rejection code. This contradicts the protocol's statement that the validator cannot detect
   the leak, which holds only at the time `i+1` arrives. It needs a protocol change and is
   the most promising of these.
2. **Per-lane ordering in the sequencer (NOT BUILT).** The ordering service could hold a
   submission whose predecessor on the same lane has not arrived, using the submitter's
   claimed index as an ordering hint only (never for validity). This makes out-of-order
   sequencing within a lane rarer; it adds latency and a trusted ordering step, and a
   dishonest operator can ignore it.
3. **A smaller default depth or an adaptive depth (NOT BUILT).** The holder could lower its
   own pipeline depth after any re-anchor. The measured price of depth 1 is 43% of
   throughput, so this trades throughput for a smaller window and only after a fault.
4. **Commit two ahead (NOT BUILT).** Each authorization could also commit to `c_{i+2}`. This
   does not remove the leak of `pk_{i+1}`; it only lets the validator check, when `i` opens
   `c_{i+1}`, that the chain is consistent. Listed to record that it does not help.

## Not done

No validator change, no protocol change and no new code came from this spike. Idea 1 would
need a section 6 change in the protocol, a new rejection code in the closed set, a lane-state
field and tests; that belongs in a later flight.
