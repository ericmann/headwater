# The quantum day across domains

This page covers what happens when linked domains reach their quantum days at different times: what each domain refuses, what a refused contract does next and how operators propose one date to several domains. It explains `PROTO §16`, which builds on `PROTO §9` and on step 6 of `PROTO §15.2`, and how an algorithm sunset on one domain differs from its quantum day.

## Each domain decides for itself

A **quantum day** is a record on one domain, signed by that domain's governance members and no one else's (`PROTO §9`, [quantum day](08-quantum-day.md)). There is no network-wide record and no body that decides for several domains. A domain with none keeps accepting classical lanes however many of its peers have cut over.

The record's **effective time** is a record time of the domain that holds it, and it is compared only with record times of that domain. No rule compares a record time of one domain with a record time of another (`PROTO §7`): each domain has its own ordering service, and nothing makes two of their clocks agree. Two records carrying the same number therefore take effect when each domain's own record time reaches it, which need not be the same moment.

The protocol also never asks a domain whether a peer has passed its day. What a target checks is what is in front of it: its own quantum day, its own link for the source, and the authorizations inside the evidence.

## What a domain past its day refuses

| What arrives | Outcome | Where the rule is |
|---|---|---|
| A submission authorized on a classical lane | `E_QUANTUM_DAY` | Rule 11 (`PROTO §6.1`) |
| A new `Chain` delegation | `E_QUANTUM_DAY` | `PROTO §4.2` |
| An `Assign` whose own authorization used a `Chain` lane | `E_QUANTUM_DAY`, recorded as `Refused` | Step 6 of `PROTO §15.2` |
| An `Assign` whose evidence shows an unassign authorized on a `Chain` lane of the peer | `E_QUANTUM_DAY`, recorded as `Refused` | Step 6 of `PROTO §15.2` |

An authorization with an empty `pk` used a **static lane**; one that reveals a key used a `Chain` lane. That is how a target reads which kind the source used, from nothing but the evidence.

The last row is the one that exists only in a network. A domain that has stopped trusting classical signatures would otherwise accept a contract whose departure rested on one, signed on a peer that has not cut over yet.

## A sunset is not a quantum day

On a version-2 genesis a record can retire one classical algorithm and leave another in service, an algorithm sunset (`22-profiles-and-algorithm-sunset.md`). That does not make the quantum day effective, so it does not trigger step 6 for what happened on a peer: a domain that has retired `p256` and kept `p384` still accepts a contract unassigned under `p256` on a peer, unless the link is `PqOnly` (`PROTO §16`). This build does refuse an `Assign` whose own authorization is on a lane of a retired algorithm, as its reading of step 6.

Domains on different profiles link and reassign like any others (`PROTO §16`). A party registers on a domain only if that domain accepts its root algorithm.

## Why an assign is exempt from rule 11

Rule 11 does not apply to the authorizations of an `Assign` submission (`rule_11_does_not_apply_to_an_assign`). Step 6 covers the source submission and the `Assign` submission alike instead.

The difference is what is left behind. Rule 11 rejects and changes nothing but the lane. A contract in transit has already left its source, so a bare rejection would leave the reassignment undecided: the source could not tell whether the target might still accept it, and so could never safely take the contract back. Step 6 records `inbound[reassignment_id] = Refused` as it rejects. The target will never accept that reassignment, and the outcome in its batch log is proof of it.

It follows that an `Assign` is rejected with `E_QUANTUM_DAY` only by step 6, and only together with a recorded refusal (`no_quantum_day_outcome_on_an_assign_without_a_refusal`).

Steps 1 to 5 still come first. An assign that fails one of them, for example with `E_UNKNOWN_PARTY` because a registration has not been relayed, gets that code and refuses nothing, whatever lanes it used.

## Bringing a refused contract home

The owner reclaims on the source with the evidence of the refusal (`PROTO §15.3`, [reassignment](18-reassignment.md)), and the contract is active there again, unchanged. To move it after that, unassign it from a `Static` lane and assign it from a `Static` lane. The new unassign has its own record time and so a new `reassignment_id`; the refused one stays refused, and presenting its assign again is `E_REPLAY`.

A `Static` lane can be created before or after a quantum day. A `Reclaim` is an ordinary submission under rule 11, so if the source has passed its own day by then, the reclaim has to come from a `Static` lane too.

```mermaid
sequenceDiagram
  participant M as Party M
  participant A as Participant a
  participant SC as Sequencer coop
  participant SM as Sequencer main
  Note over SM: the quantum day of main is effective
  Note over SC: coop has none
  M->>A: POST /v1/reassign (coop to main)
  A->>SC: POST /v1/submit (Unassign on a Chain lane)
  SC-->>A: accepted
  A->>SM: POST /v1/submit (Assign with the evidence)
  SM-->>A: E_QUANTUM_DAY, recorded as Refused
  M->>A: POST /v1/reclaim
  A->>SC: POST /v1/submit (Reclaim with the refusal's evidence)
  SC-->>A: accepted, the contract is active on coop
```

S19 runs this on the network: the classically authorized unassign is accepted on `coop`, the assign is refused by `main` (`S19-E1`, `C-49`), presenting it again is a replay (`S19-E2`), the reclaim restores `coop`'s state digest (`S19-E3`, `C-50`), and the same contract then moves from `Static` lanes (`S19-E5`). It also shows the mirror case, a `Static` unassign whose assign came from a `Chain` lane (`S19-E6`).

## Applying the policy to one peer early

A link carries an **inbound policy** (`PROTO §14.2`, [domains and links](17-domains-and-links.md)). With `inbound = PqOnly`, step 6 applies to every assign arriving from that peer, whether or not any quantum day is scheduled on either side (`assign_step_6_pq_only_link_refuses_a_classical_source`). The refusal is recorded in the same way and the contract can be reclaimed in the same way.

The policy covers only assigns of contracts coming from that peer, where it asks for `Static` lanes on both sides, as above. Every other command on the domain is unaffected. `hw link --domain <d> --peer <p> --inbound pq-only` records it, and `link.inbound` sets the default.

## Proposing one date to several domains

```text
hw governance quantum-day --domains coop,bank --effective <t>
```

`<t>` is a record time in microseconds, or `+<ms>` from the clock of the host running the command, read once. The command builds one `QuantumDay` per named domain, all with that effective time and each with its own nonce, attaches the approvals of that domain's own members (their keys are under `<governance dir>/<label>/`), submits each to its domain's ordering service and prints one line per domain. The sequencers are named with `--network` or `HW_NETWORK`.

What it coordinates is the number proposed. What it does not:

- It is not atomic. Every domain is tried, and one may accept while another rejects, for instance with `E_GOVERNANCE` for too few approvals or too short a notice. The command then exits with an error, and the accepted records stand.
- It gives no domain's members a say on another domain. An approval binds the domain it names, and a record sent elsewhere is `E_WRONG_DOMAIN`.
- It does not make the domains cut over at the same moment. Each uses its own record time.
- It holds nothing together afterwards. While a date is pending, each domain can move it by its own governance alone.

Coordinating a network's cutover is therefore operational: agree a date, propose it to each domain, and check each domain's answer. Until the last domain has passed it, the refusals above are what keeps a classical authorization on one side from carrying a contract into a domain that no longer accepts it.

S19 ends by proposing one time to `coop` and `bank`, after `main` has already passed its own day: each domain accepts one record signed only by its members, after the time a classical submission is `E_QUANTUM_DAY` on all three (`S19-E7`), and on each the state digest is the same immediately before and after the effective time (`S19-E8`).
