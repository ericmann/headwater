# Headwater

Headwater is a proof-of-concept ledger built to check one design from a white paper. Every
party's identity is a post-quantum root key. Day-to-day transactions are signed with
single-use classical keys that sit behind hash commitments, so each key is revealed once and
never used again. Every validity decision is made against record time attested by a
post-quantum signature from the ordering service. "Headwater" is a working name.

It is for engineers and reviewers who want to run the design, see each claimed property pass
or fail on their own machine, and reproduce the size and throughput numbers. It is not a
product: each domain has one ordering operator, there is no authentication on the HTTP APIs,
and nothing persists beyond append-only logs.

The reference documentation, with the actors, the cryptography, every protocol flow and the
code map, starts at [the guide](docs/guide/README.md).

## The five-minute run

You need Docker with the compose plugin. You do not need a Rust toolchain: everything builds
inside the image.

```sh
# one ordering service and three participants, running
docker compose -f deploy/compose.yaml up

# scenarios S1 to S26, each in a fresh environment, with a readable transcript
./scripts/demo.sh all

# the benchmarks (about ten minutes); writes docs/bench/RESULTS.md
./scripts/bench.sh
```

`./scripts/demo.sh <id>...` runs only the scenarios you name and writes each transcript to
`out/transcripts/<id>.txt`. It exits non-zero unless every scenario it ran passed. The
benchmark report, `docs/bench/RESULTS.md`, states the machine and commit it was measured on.

## The network of domains

A **domain** is one ordering service, one record time, one governance and one contract store.
Domains here are federated: independently governed, and synchronized only through the links
their operators choose. The network topology (`deploy/compose.network.yaml`) has three of
them and three participants:

| Participant | Follows |
|---|---|
| a | `coop` (a tributary domain) and `main` (the shared domain) |
| b | `bank` (a tributary domain) and `main` |
| c | `main` |

No link is part of any genesis. Each domain's governance records the peers it accepts, and the
demo runner sets the links a scenario needs: `coop` and `main` accept each other, and so do
`bank` and `main`. The two tributary domains have no link. A party has one post-quantum root
on every domain and separate lanes on each; a contract moves between linked domains by
reassignment, an unassign on the source and then an assign on the target that carries the
source's attested evidence. <!-- claim: C-39, C-40, C-41 -->

The scenario that shows the point of it is S18, where a credit-union member on `coop` settles
with a bank customer on `bank` over `main`:

```sh
./scripts/demo.sh S18
```

To walk through a move by hand, with every command run inside the image:

```sh
docker compose -f deploy/compose.yaml build
docker compose -f deploy/compose.network.yaml up -d --wait
hw() { docker compose -f deploy/compose.network.yaml run --rm -T demo hw "$@"; }
A=http://participant-a:7100

# each side's governance accepts the other
hw link --domain coop --peer main
hw link --domain main --peer coop
hw links --participant $A --domain coop

# one identity: register on coop, relay the same registration to main, a lane on each
hw party create --participant $A --domain coop --label M       # prints party_id=<M>
hw party registration --participant $A --party <M> --out /work/out/M.registration
hw register --participant $A --domain main --relay /work/out/M.registration
hw lane create --participant $A --domain coop --party <M>
hw lane create --participant $A --domain main --party <M>

# a contract on coop, moved to main
hw iou issue --participant $A --domain coop --issuer <M> --owner <M> --amount 100
hw contracts --participant $A --domain coop --template Iou     # prints id=<contract>
hw reassign --participant $A --contract <contract> --from coop --to main --party <M>
hw contracts --participant $A --domain main --template Iou
hw reassignments --participant $A --domain main

docker compose -f deploy/compose.network.yaml down -v
```

On a p256 lane the unassign is a 367-byte envelope and the assign 4319 bytes, most of which is the source domain's post-quantum attestation. <!-- claim: C-59, C-63, C-65 -->

Through compose on one machine, the median time from submitting an unassign to seeing its assign accepted was 294 ms. <!-- claim: C-81 -->

One domain sequenced 1050 transactions per second there and three domains 2720 in total; domains on one host share its cores, so this is not a prediction for separate hosts, and none of these is a production number. <!-- claim: C-83, C-85 -->

## The scenarios

Each scenario is an automated test with a transcript (`docs/scenarios.md` has the exact
steps). Its last line is a verdict; the expected one is below.

- **S1: register, delegate, transact.** Registration, delegation and create are accepted; the revealed key, signature and next commitment total 129 bytes of key material in a 351-byte envelope; the three participants report the same state digest; the root key signed exactly twice. <!-- claim: C-03, C-05 -->
- **S2: a key is good once.** Resubmitting the create, and a new command signed with the spent key, are both `E_COMMITMENT_MISMATCH`; the lane is untouched.
- **S3: record time decides expiry.** A command after `not_after` is `E_EXPIRED` and still consumes its link; a lane that is not yet valid gives `E_NOT_YET_VALID`.
- **S4: revocation and supersession.** A revoked lane is `E_REVOKED`; a lane that supersedes another is accepted and the superseded one is `E_REVOKED`.
- **S5: evidence without trusting classical signatures.** An evidence bundle verifies offline with only the ordering public key; a flipped entry bit, a flipped attestation bit and a swapped header each fail with a distinct error.
- **S6: authority follows the contract.** A non-owner's transfer and a direct create by the wrong party are `E_AUTHORIZATION`; the owner's transfer is accepted, the new contract is signed by the issuer who signed nothing, and no contract contains a key.
- **S7: lanes, pipelining and an abandoned submission.** Every create is accepted; a dropped submission makes the later ones on its lane `E_COMMITMENT_MISMATCH`; the holder rule supersedes the lane, a late delivery is `E_REVOKED`, the failed commands are re-signed and the final count equals the number of creates submitted.
- **S8: quantum day.** One governance member alone is `E_GOVERNANCE`; two schedule the day; after it a classical submission and a new classical delegation are `E_QUANTUM_DAY`; the state digest is identical either side of the cutover; a `Static` lane then transfers an `Iou` that existed before it.
- **S9: moving the date.** A second record at an earlier time is accepted and classical submissions are rejected from it; a later record after that time is `E_DUPLICATE`.
- **S10: two-of-three without threshold signatures.** A treasury contract with three members executes after two approvals; an early execute and a repeated approval are `E_CHOICE_FAILED`; an execute past its expiry fails; the same flow works on `Static` lanes after a quantum day, and the workspace links no threshold, MPC or aggregate signature crate.
- **S11: an adversary who has the key.** Given a classical private key, the adversary's reused-key submission and backdated submission are `E_COMMITMENT_MISMATCH`, its forged delegation is `E_BAD_ROOT_SIGNATURE`, its forged evidence fails to verify, and a tap sees no key early when submissions are sealed.
- **S12: the gap this proof of concept does not close.** A dishonest ordering operator with a fast machine wins the race: `PASS known gap demonstrated: a dishonest ordering operator with a fast machine wins`. Below the batch interval the forgery goes first; above it the honest submission does.
- **S13: one identity, three domains.** The same registration is accepted on a tributary domain and on the shared one under one party id; a delegation or a submission made for one domain is `E_WRONG_DOMAIN` on another, and a key revealed there opens nothing here: `E_COMMITMENT_MISMATCH`.
- **S14: links are a governance decision.** A link short of approvals is `E_GOVERNANCE`, the same record twice `E_DUPLICATE`, a link to oneself `E_BAD_ARGS`; without a link an unassign or an assign is `E_UNKNOWN_DOMAIN`, and each end decides for itself.
- **S15: a contract moves from a tributary domain to the shared domain.** `hw reassign` unassigns on `coop` and assigns on `main` with the evidence bundle; the contract keeps its id, the three participants of `main` agree on its state, the bundle verifies with `coop`'s ordering key alone, and the new owner can be paid there.
- **S16: a reassignment cannot be forged, replayed or bent.** A contract in transit cannot be spent at its source; a changed contract, a flipped bit, evidence of a rejected unassign or an attestation by another key are `E_BAD_EVIDENCE`; a stranger is `E_AUTHORIZATION`, a second delivery `E_REPLAY`, a proposal `E_NOT_REASSIGNABLE`.
- **S17: the participant finishes what it started** (over compose only). A participant stopped after the unassign and before the assign reads its journal when it comes back and sends the assign: accepted once on `main`, and the contract is active there and nowhere else.
- **S18: a credit-union member settles with a bank customer.** The two tributary domains have no link; each side moves its `Iou` to `main`, one `Swap` settles both legs or neither, and the bank's paper goes home with the credit-union member to `coop`; summed over the three domains, nothing is created or lost.
- **S19: domains reach quantum day at different times.** A classical move into a domain past its day is refused and recorded as refused, and only then can the source take the contract back; a post-quantum move goes through; each domain's day is its own record and its own time, and the contract store does not change across it.
- **S20: accumulating authorization, and a proposal that lapses.** Each approval is its own transaction with one signer and an evidence bundle; the proposal has a new contract id after every step; past its expiry it cannot be executed, `Renew` brings it back with no approvals, and the treasury party signs nothing after the treasury exists.
- **S21: a contract left in transit.** A target that unlinks the source after the unassign leaves the contract active nowhere, and a rejected assign proves nothing the source can act on: `PASS known limitation demonstrated: a contract waits in transit while its target refuses the link`. When the link returns, the same assign is accepted.
- **S22: the first scenario again, on the larger set.** On a domain whose genesis names the `cnsa` choices, a party with an `ml-dsa-87` root registers, delegates a `p384` lane and creates an `Iou`, every submission sealed: the revealed key, signature and next commitment, the canonical authorization and envelope and the delegation record are printed beside their S1 values, the attestation is checked under the genesis ordering key, and a spent key and a damaged bundle are refused: `PASS the first scenario again, on the larger set`.
- **S23: a domain accepts only what its genesis names.** On the same domain a hash-based root, a `p256` `Chain` lane and an `ml-dsa-44` `Static` lane are each `E_ALGORITHM`, a sealed submission in the older form is refused before ordering and leaves no entry, and a quantum day naming `p256` is `E_BAD_ARGS`: `PASS a domain accepts only what its genesis names`.
- **S24: quantum day on the larger set.** Governance retires the one classical algorithm the domain accepts: a submission before the effective time is accepted, a submission and a new delegation on that algorithm after it are `E_QUANTUM_DAY`, the contract-store digest does not change across it, and a transfer from a post-quantum `Static` lane is accepted, with both authorization sizes printed: `PASS quantum day on the larger set`.
- **S25: sunsetting one curve and keeping another.** On a domain that accepts two `Chain` algorithms, governance retires one, moves the date later and then earlier, and the status shows one pending retirement; after the date the retired algorithm is `E_QUANTUM_DAY` for a submission and a delegation while the other is accepted, the contract-store digest does not change, retiring it again is `E_DUPLICATE`, and once the other is retired too every classical submission is refused and the status reports the quantum day as effective: `PASS sunsetting one curve and keeping another`.
- **S26: a tributary on one profile, a confluence on another.** Each domain chooses its own algorithms: a contract unassigned on one curve is assigned on another once each domain has linked the other, but a party whose root the confluence does not accept cannot be assigned a contract there, and its registration is `E_ALGORITHM`: `PASS known limitation demonstrated: a root cannot follow its party to a domain that does not accept its algorithm`.

## Profiles

A domain's genesis states which algorithms it accepts, one set for each role: the party root, the `Chain` lane, the `Static` lane, the ordering key, the governance keys and the sealing set. Two named choices exist, and a genesis may name others.

- The `default` profile: hash-based and `ml-dsa-65` roots, `p256` and `ed25519` `Chain` lanes, an `ml-dsa-44` `Static` lane, `ml-dsa-65` ordering and governance keys, and a sealing set of `x25519` with `ml-kem-768`.
- The `cnsa` profile: `ml-dsa-87` roots, `p384` `Chain` lanes, `ml-dsa-87` `Static` lanes, `ml-dsa-87` ordering and governance keys, and a sealing set of `p384` with `ml-kem-1024`. It follows the CNSA suites' signature and key-establishment choices, and nothing more: the hash is not one of them.

`H` stays `SHA3-256` with 32-byte outputs under every profile. <!-- claim: C-110 -->

What the larger set costs, on the same machine and driver (each number is a median, and none is a production number; the whole comparison is in `docs/bench/RESULTS.md`):

- One transaction's envelope is 351 bytes on a `p256` lane, 399 bytes on a `p384` lane and 4881 bytes on an `ml-dsa-87` `Static` lane. <!-- claim: C-05, C-113, C-116 -->
- A batch attestation is 4627 bytes on a `cnsa` domain. <!-- claim: C-128 -->
- End to end, `p384` lanes sequenced about half as many transactions per second as `p256` lanes. <!-- claim: C-155 -->
- A reassignment's largest record, a `Reclaim` on an `ml-dsa-87` lane, is 24302 bytes. <!-- claim: C-138 -->

A root algorithm a domain does not accept cannot follow its party there. <!-- claim: C-109 -->

## Limitations

Stated so nobody reads this as more than it is (the protocol's section 13, in substance):

- A single ordering operator per domain with no fault tolerance. It is trusted for liveness and, as S12 shows, not defended against for key theft.
- No root key rotation or recovery.
- No payload confidentiality: every participant of a domain sees every contract on it. Sealed submissions are the only encryption.
- No way to verify a peer domain's history beyond its ordering attestation (the protocol's section 14.3).
- No recovery for a contract left in transit by an unlinked or unavailable target (the protocol's section 15.5).
- No rotation of a domain's ordering key.
- No pruning of reassignment bookkeeping.
- No formal security proof.
- A hash `H` fixed at 256 bits whatever the profile, so identifiers and commitments do not reach the hash strength the CNSA suites name. <!-- claim: C-110 -->
- An algorithm sunset on a target domain that does not look at which classical algorithm authorized an unassignment elsewhere (the protocol's section 16). <!-- claim: C-111 -->

Two more limits come from what the scenarios show:

- **The pipelining residual window.** A holder may keep several submissions in flight on one lane. If an earlier one is not sequenced and a later one is, the later key is public while its commitment could still become the open one, and the validator cannot see that. The participant's holder rule stops the lane and issues a superseding delegation, but the time between the leak and that delegation being sequenced is a window this build does not close. `docs/spikes/pipelining.md` records measurements and ideas, none built.
- **The dishonest-operator gap.** The ordering operator reads submissions before they are ordered, so one with a fast machine and a derived key can put its own submission first (S12). Closing it needs a fault-tolerant ordering group and encrypt-then-order, which are later work.

## What is claimed

Every claim, and the test, scenario assertion or benchmark key that backs it, is a row of
[`docs/CLAIMS.md`](docs/CLAIMS.md). The sizes are exact. The timings and throughputs come
from one machine and are compared by ratio, because none of them is a production number. The
saving the design claims is bytes per transaction, not CPU time.

## How to cite

The design is described in the white paper
"Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed" by Eric
Mann. To cite this implementation, name the paper, the author and the repository, with the
commit you ran:

> Eric Mann. Headwater: a proof-of-concept post-quantum ledger. https://github.com/ericmann/headwater, commit `<hash>`. Reference implementation of "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed".

## License

Apache-2.0. See `LICENSE` for the license text and `NOTICE`, which redistributions must
retain.
