# Submissions

This page covers what a submission is, what an authorization signs, the twelve rules the ledger applies to a submission in order, the rejection code each yields, the pipelining of several submissions on one lane and the holder rule that follows from it, and every rejection code with its causes. It explains `PROTO §5` (commands and submissions), `PROTO §6.1` (submission rules), `PROTO §6.2` (pipelining) and `PROTO §6.3` (rejection codes). The lanes a submission uses are on `04-identity-and-lanes.md`; the contract rules behind the interpretation stage are on `07-contracts.md`.

## Commands, authorizations and submissions

A **command** is one of five things (`PROTO §5`):

| Command | What it does |
|---|---|
| `Create { template, args }` | Makes a contract |
| `Exercise { contract_id, choice, args }` | Exercises a choice on an active contract |
| `Unassign { contract_id, target, contract_digest }` | Takes a contract off this domain, toward a linked one |
| `Assign { contract, evidence }` | Makes a contract that left a peer active here |
| `Reclaim { evidence }` | Brings back a contract its target refused |

The last three are the reassignment commands of `18-reassignment.md`. Its hash is `command_hash = H("hw/command/v1", canonical Command)`.

An **authorization** is one party's consent to a command on one of its lanes:

| Field | Meaning |
|---|---|
| `party` | The party that signs |
| `delegation_id` | The lane it signs on |
| `index` | The link number `i`, informational: the commitment check is what binds |
| `pk` | On a `Chain` lane the revealed single-use key `pk_i`; on a `Static` lane empty |
| `c_next` | On a `Chain` lane the next commitment `c_{i+1}`; on a `Static` lane 32 zero bytes |
| `sig` | The signature |

A **submission** is what a client hands to the ordering service:

| Field | Meaning |
|---|---|
| `domain` | The domain id from genesis |
| `submission_id` | 16 random bytes; the replay protection of `Static` lanes |
| `max_sequencing_time` | The latest record time at which the submission may be sequenced |
| `command` | The command |
| `authorizations` | One to `limits.max_authorizations` authorizations, one per party |

Each authorization signs

```text
H("hw/tx/v1", domain || submission_id || u64(max_sequencing_time) || command_hash
              || party || delegation_id || u64(index) || c_next)
```

The signature covers `c_next`, so the next link of the chain is bound to this transaction. A submission with several authorizations is how more than one party consents to one command; every party signs the same command and each signature covers its own `party`, `delegation_id`, `index` and `c_next`.

The ordering service orders an **envelope**, of which a submission is one kind, and assigns it a record time `t` (`PROTO §7`). The ledger then decides the outcome with `hw_ledger::apply`; the rules below are that decision for a submission, implemented in `crates/hw-ledger/src/submission.rs`.

## The three stages and consume on sequencing

The twelve rules fall into three stages.

1. Structural checks (rules 1 to 3). Any failure rejects with no state change.
2. The **link** step (rules 4 to 7), run for each authorization in list order. A link is one use of a lane. Rule 7 consumes it. After every authorization has been through the step, if any failed, the submission is rejected with the first failure's code; links consumed by the others stay consumed.
3. The **window check** (rules 8 to 12), run for each authorization with `t` the record time. A failure rejects the submission and links stay consumed. Then interpretation (`PROTO §10`, or `PROTO §15` for the three reassignment commands) runs with the authorizing parties as the initial authority set; its failures also leave the links consumed and the contract store unchanged.

The principle behind stages 2 and 3 is **consume on sequencing**: once a submission that reveals a matching key is sequenced, that key is public, so the link is spent whatever happens to the business transaction. A rejected submission on a `Chain` lane therefore still advances `open_commit` if it passed rule 7.

One check comes before rule 1 in the code: the number of authorizations must be at least one and at most `limits.max_authorizations`, else `E_MALFORMED`. The protocol states the bound with the `Submission` type and lists no code for it.

```mermaid
flowchart TD
    A["Submission at record time t"] --> N{"authorization count within limits.max_authorizations"}
    N -->|no| NR["E_MALFORMED"]
    N -->|yes| R1{"Rule 1: domain"}
    R1 -->|no| X1["E_WRONG_DOMAIN"]
    R1 -->|yes| R2{"Rule 2: parties and delegations"}
    R2 -->|no| X2["E_UNKNOWN_PARTY, E_UNKNOWN_DELEGATION, E_DUPLICATE_PARTY"]
    R2 -->|yes| R3{"Rule 3: Static replay"}
    R3 -->|no| X3["E_REPLAY"]
    R3 -->|yes| L["Link step per authorization"]
    L --> R4{"Rule 4: lane Open"}
    R4 -->|no| X4["E_LANE_CLOSED, E_REVOKED"]
    R4 -->|yes| R5{"Rule 5: commitment opens"}
    R5 -->|no| X5["E_COMMITMENT_MISMATCH"]
    R5 -->|yes| R6{"Rule 6: signature verifies"}
    R6 -->|no| X6["E_BAD_SIGNATURE, Chain lane closes"]
    R6 -->|yes| R7["Rule 7: link consumed"]
    R7 --> W["Window checks per authorization"]
    X4 --> F["first failure rejects the submission"]
    X5 --> F
    X6 --> F
    W --> R8{"Rule 8: t at most max_sequencing_time"}
    R8 -->|no| X8["E_MAX_SEQUENCING_TIME"]
    R8 -->|yes| R9{"Rule 9: inside the window"}
    R9 -->|no| X9["E_NOT_YET_VALID, E_EXPIRED"]
    R9 -->|yes| R10{"Rule 10: uses within max_uses"}
    R10 -->|no| X10["E_MAX_USES"]
    R10 -->|yes| R11{"Rule 11: lane not classical after quantum day, Assign exempt"}
    R11 -->|no| X11["E_QUANTUM_DAY"]
    R11 -->|yes| R12{"Rule 12: template and amount in scope"}
    R12 -->|no| X12["E_OUT_OF_SCOPE"]
    R12 -->|yes| I["Interpretation"]
    I -->|fails| X13["E_AUTHORIZATION, E_CONTRACT_NOT_ACTIVE, E_UNKNOWN_TEMPLATE, E_UNKNOWN_CHOICE, E_BAD_ARGS, E_CHOICE_FAILED"]
    I -->|reassignment fails| X14["E_UNKNOWN_DOMAIN, E_NOT_REASSIGNABLE, E_BAD_EVIDENCE and others of PROTO 15"]
    I -->|succeeds| OK["Accepted"]
```

## The rules

Every rule has a test named after it in `crates/hw-ledger/tests/` that fails if the rule is removed. A rule with several tests names the most direct one.

### Rule 1

Checks that `domain` is this domain. Rejection: `E_WRONG_DOMAIN`. A submission signed for another ledger is refused before anything else is read, so a lane and a signature cannot be replayed across domains.

Test: `rule_6_1_01_wrong_domain`

### Rule 2

Checks that every authorization names a registered party and a delegation of that party, and that no party appears twice. Rejections: `E_UNKNOWN_PARTY`, `E_UNKNOWN_DELEGATION` (also when the delegation exists but belongs to another party), `E_DUPLICATE_PARTY`. A party that signs twice would count twice towards an authority set; one signature per party keeps the set a set.

Test: `rule_6_1_02_unknown_party`

### Rule 3

For a `Static` lane, checks that `submission_id` has not been seen on that lane. Rejection: `E_REPLAY`. A static key is reused, so an identical submission could otherwise be sequenced again; a chain lane needs no such check because its commitment advances.

Test: `rule_6_1_03_static_replay`

### Rule 4

Checks that the lane status is `Open`. Rejections: `E_LANE_CLOSED` for a closed lane, `E_REVOKED` for a revoked one. No state changes for this lane. A lane that has been withdrawn or whose key is public must not authorize anything.

Test: `rule_6_1_04_closed_lane`

### Rule 5

For a `Chain` lane, checks that `H("hw/commit/v1", alg || pk)` equals `open_commit`. Rejection: `E_COMMITMENT_MISMATCH`. No state change for this lane. The commitment is what ties the revealed key to the delegation, which never contained a key.

Test: `rule_6_1_05_commitment_mismatch_leaves_lane_unchanged`

### Rule 6

Checks that the signature verifies under `pk` on a `Chain` lane, or under the delegated key on a `Static` lane. Rejection: `E_BAD_SIGNATURE`. On a `Chain` lane the status also becomes `Closed`, because a key that matches the open commitment is now public and anyone could sign with it. A bad signature on a `Static` lane closes nothing, since its key was never secret.

Test: `rule_6_1_06_bad_signature_closes_chain_lane`

### Rule 7

Consumes the link: `uses += 1`, and on a `Chain` lane `open_commit = c_next`. Rejection: none; this is the state change that the rest of the submission cannot undo. The key is public now, so keeping the old commitment open would only leave a lane that an attacker could use.

Test: `rule_6_1_07_link_consumed_and_commitment_advances`

### Rule 8

Checks `t <= max_sequencing_time`. Rejection: `E_MAX_SEQUENCING_TIME`. A submitter bounds how late its submission may be ordered, so an authorization delayed in the queue cannot be used long after it was signed. The participant picks a bound at most `submit.max_sequencing_ms` after its own clock; the ledger enforces only this rule, since it cannot know when the submission was signed (`PROTO §7`).

Test: `rule_6_1_08_max_sequencing_time`

### Rule 9

Checks `not_before <= t` and `t <= not_after`, both inclusive. Rejections: `E_NOT_YET_VALID` and `E_EXPIRED`. Record time, not the signer's clock, decides whether a lane is inside its window.

Test: `rule_6_1_09_not_yet_valid`

### Rule 10

Checks `uses <= max_uses` after the increment of rule 7. Rejection: `E_MAX_USES`. A lane is bounded in how many times it may be used.

Test: `rule_6_1_10_max_uses`

### Rule 11

If the lane is classical and a quantum day is effective at `t`, rejects with `E_QUANTUM_DAY`. After the effective time a classical signature is no longer evidence of anything, so no classical lane authorizes (`08-quantum-day.md`). The link stays consumed.

Rule 11 does not apply to the authorizations of an `Assign` submission (test `rule_11_does_not_apply_to_an_assign`). The quantum-day gate for an `Assign` is step 6 of `PROTO §15.2`, which also records the refusal that lets the contract go home (`19-quantum-day-across-domains.md`).

Test: `rule_6_1_11_classical_lane_rejected_at_and_after_effective_time`

### Rule 12

Checks that the command's template is in `scope.templates` (or the list is empty) and that its `amount` argument, if the template declares one, is at most `scope.max_amount`. Rejection: `E_OUT_OF_SCOPE`. An `Exercise` is checked against the template and amount of the contract it names. For `Unassign`, `Assign` and `Reclaim` they are those of the contract being moved. A command whose template or contract cannot be found is left for interpretation to report. The scope is what lets a party hand out a lane that can do less than the party can.

Test: `rule_6_1_12_template_out_of_scope`

## Pipelining and the holder rule

**Pipelining** (`PROTO §6.2`) is keeping up to `lane.pipeline_depth` submissions in flight on one lane. Submission `i+1` reveals `pk_{i+1}` before the validator has opened `c_{i+1}`, because that commitment becomes `open_commit` only when submission `i` is sequenced.

If submission `i` is not sequenced and `i+1` is, `i+1` fails rule 5 with `E_COMMITMENT_MISMATCH` and the lane state does not change. But `pk_{i+1}` is now in the log, and `c_{i+1}` would become the open commitment if `i` were sequenced later. The validator cannot detect this, because it has never seen `c_{i+1}`.

The **holder rule** is the response. On any `E_COMMITMENT_MISMATCH` for its own lane, and on any submission not sequenced by its `max_sequencing_time`, the participant must stop using the lane and issue a new delegation with `supersedes` set to the old one (**re-anchor**). The residual window, between the leak and the superseding delegation being sequenced, is a known limitation (`10-limitations.md`). Scenario S7 shows the sequence, and measures the time from the first mismatch to the superseding record.

<!-- flow: pipelining-drop-reanchor -->

```mermaid
sequenceDiagram
    participant P as Participant a
    participant S as Sequencer
    P-x S: POST /v1/submit (submission i, dropped before it arrives)
    P->>S: POST /v1/submit (submission i+1, reveals pk_i+1)
    Note over S: rule 5, E_COMMITMENT_MISMATCH, lane unchanged
    P->>S: POST /v1/submit (submission i+2)
    Note over S: rule 5, E_COMMITMENT_MISMATCH, lane unchanged
    Note over P: holder rule, stop using the lane
    P->>S: POST /v1/submit (new delegation, supersedes the old lane)
    Note over S: accepted, the old lane becomes Revoked
    P->>S: POST /v1/submit (late delivery of submission i)
    Note over S: rule 4, E_REVOKED
    P->>S: POST /v1/submit (the failed commands, signed again on another lane)
    Note over S: Accepted
```

## Rejection codes

`PROTO §6.3` closes the set: these twenty-nine codes, each printed exactly as written. A rejected envelope stays in its batch and its outcome is part of what the participants replay. The causes are those of the code as built.

| Code | Causes |
|---|---|
| `E_WRONG_DOMAIN` | A submission, a delegation, a quantum-day record or a domain link names another domain (rule 1; `PROTO §4.2`; `PROTO §9`; `PROTO §14.2`) |
| `E_UNKNOWN_PARTY` | An authorization, a delegation or a revocation names a party that is not registered (rule 2); a signatory or observer of an assigned contract is not registered on the target (`PROTO §15.2`) |
| `E_UNKNOWN_DELEGATION` | An authorization names a lane that does not exist or belongs to another party (rule 2); a revocation names a lane the party does not own |
| `E_DUPLICATE_PARTY` | Two authorizations of one submission name the same party (rule 2) |
| `E_REPLAY` | A `Static` lane has already seen this `submission_id` (rule 3); the target has already decided this reassignment (`PROTO §15.2`) |
| `E_LANE_CLOSED` | The lane is `Closed` (rule 4) |
| `E_REVOKED` | The lane is `Revoked` (rule 4) |
| `E_COMMITMENT_MISMATCH` | On a `Chain` lane the revealed key does not open `open_commit` (rule 5) |
| `E_BAD_SIGNATURE` | The authorization signature does not verify (rule 6) |
| `E_MAX_SEQUENCING_TIME` | The record time is after `max_sequencing_time` (rule 8) |
| `E_NOT_YET_VALID` | The record time is before `not_before` (rule 9) |
| `E_EXPIRED` | The record time is after `not_after` (rule 9) |
| `E_MAX_USES` | The lane has been used more than `max_uses` times (rule 10) |
| `E_QUANTUM_DAY` | A classical lane is used at or after an effective quantum day (rule 11), or a `Chain` delegation is made then (`PROTO §4.2`); an `Assign` is refused because the target is past its quantum day or the link is `PqOnly` and an authorization was not on a `Static` lane (`PROTO §15.2`) |
| `E_OUT_OF_SCOPE` | The template is not in the lane's scope, or the `amount` is above `max_amount` (rule 12) |
| `E_AUTHORIZATION` | A signatory of a new contract, or a controller of a choice, is not in the current authority set; a reassigner has not authorized an `Unassign`; no signatory or observer authorizes an `Assign` or a `Reclaim` (interpretation) |
| `E_CONTRACT_NOT_ACTIVE` | An `Exercise` or an `Unassign` names a contract that does not exist or is archived; a `Reclaim` names a reassignment that is not outbound here (interpretation) |
| `E_UNKNOWN_TEMPLATE` | A `Create` or an `Assign` names a template that is not registered (interpretation) |
| `E_UNKNOWN_CHOICE` | An `Exercise` names a choice the template does not declare (interpretation) |
| `E_BAD_ARGS` | The `args` do not decode, or a template refuses them, such as a `Treasury` with a threshold outside `1..=len(members)` or a duplicate member; an `Unassign` targets this domain or carries the wrong contract digest (interpretation); a domain link names this domain as its peer or a peer whose ordering algorithm is not ML-DSA-65 (`PROTO §14.2`) |
| `E_CHOICE_FAILED` | The body of a choice fails its own condition, such as approving twice or executing without enough approvals (interpretation) |
| `E_BAD_ROOT_SIGNATURE` | The self-signature of a registration, the root signature of a delegation, or that of a revocation does not verify (`PROTO §4`) |
| `E_DUPLICATE` | A registration of an existing party, a delegation with an existing id, or a quantum-day record while an earlier one is effective (`PROTO §4`; `PROTO §9`); a link nonce already used for the peer (`PROTO §14.2`); a contract with the assigned id already active (`PROTO §15.2`) |
| `E_GOVERNANCE` | A quantum-day record has fewer than `governance.threshold` distinct valid approvals, or an effective time that is too near (`PROTO §9`); a domain link has fewer approvals than the threshold (`PROTO §14.2`) |
| `E_MALFORMED` | An envelope that does not decode; an authorization count outside its bounds; a registration, delegation or quantum-day record whose fields are not allowed, such as a label over 64 bytes, a window that ends before it begins, `max_uses` of zero, or an algorithm the ledger rules do not allow |
| `E_UNKNOWN_DOMAIN` | The other domain of a reassignment is not a linked peer here: no active link for the target of an `Unassign` or the source of an `Assign`, no link record at all for a `Reclaim` (`PROTO §15`) |
| `E_NOT_REASSIGNABLE` | The template of the contract names no reassigners, so it cannot move (`PROTO §15.1`) |
| `E_BAD_EVIDENCE` | The evidence bundle of an `Assign` or a `Reclaim` does not verify under the peer's ordering key, or does not prove what the command needs (`PROTO §15.2`, `PROTO §15.3`) |
| `E_ALGORITHM` | A registration whose `root_alg` the domain's genesis does not accept, or a delegation whose `alg` the genesis does not accept for its kind; a byte that names no row of the algorithm table is refused the same way (`PROTO §4.1`, `PROTO §4.2`, `PROTO §12`). It is checked after the envelope decodes and the domain matches, and before the root signature |

The stage and rule that yields a code decides which of several simultaneous failures is reported: the order above in `PROTO §6.1` is the order the ledger checks, and the first failure of the link step is the one the submission carries.
