# Reader output against the native templates

Left of each pair: what `reader-output.txt` shows for the compiled DAR. Right: what `crates/hw-contracts/src/` declares. The reader executes nothing, so "same" means the same declaration and the same checks in the same order, not the same behaviour observed.

## Fields

| Template | Compiled fields | Native arguments | Result |
|---|---|---|---|
| `Iou` | `issuer : PARTY`, `owner : PARTY`, `amount : INT64` | `issuer`, `owner`, `amount: u64` | same, amount is signed |
| `Treasury` | `treasuryParty`, `members : LIST PARTY`, `threshold : INT64`, `label : TEXT` | `treasury_party`, `members`, `threshold: u32`, `label` | same, wider threshold |
| `Proposal` | `treasury : CONTRACT_ID`, `treasuryParty`, `members`, `threshold`, `proposer`, `action`, `expiresAt : TIMESTAMP`, `approvals` | the same eight, `expires_at: u64` milliseconds | same order, time unit differs |
| `Swap` | `partyA`, `partyB`, `iouA : CONTRACT_ID Iou`, `iouB : CONTRACT_ID Iou`, `expiresAt` | `party_a`, `party_b`, `iou_a`, `iou_b`, `expires_at` | same; the template of a referenced contract is typed in Daml, checked at run time natively |

## Signatories, observers, precondition

| Template | Compiled | Native | Result |
|---|---|---|---|
| `Iou` | signatories `toParties issuer`; observers `toParties owner`; precondition `True` | `{issuer}`; `{owner}`; none | same |
| `Treasury` | signatories `concat [toParties members, toParties treasuryParty]`; observers `[]`; precondition `threshold >= 1`, then `threshold <= length members`, then members unique | members plus treasury party; none; `check_create` makes the same three checks | same |
| `Proposal` | signatories as `Treasury`; observers `[]`; precondition `True` | members plus treasury party; none; decode only | same |
| `Swap` | signatories `concat [toParties partyB, toParties partyA]`; observers `[]`; precondition `True` | `{party_a, party_b}`; none; decode only | same |

## Choices

| Choice | Compiled consuming, controllers | Native consuming, controllers | Body: compiled against native |
|---|---|---|---|
| `Iou.Transfer` | yes, `owner` | yes, `owner` | `create Iou this{owner}`: same |
| `Iou.Redeem` | yes, `owner` | yes, `owner` | `pure ()`: same |
| `Treasury.Propose` | no, `filter (== member) members` | no, `member` if listed else empty | `create Proposal` with empty approvals: same |
| `Proposal.Approve` | yes, `member` | yes, `member` | member listed, not yet approved, recreate with the approval appended: same |
| `Proposal.Execute` | yes, `member` | yes, `member` | member listed, `get_time`, threshold met, not lapsed, `create Iou`: same checks; native tests threshold and time in one condition |
| `Proposal.Expire` | yes, `member` | yes, `member` | member listed, lapsed: same |
| `Proposal.Renew` | yes, `member` | yes, `member` | member listed, lapsed, new time in the future, recreate with no approvals: same (`newExpiresAt` for `expires_at`) |
| `Swap.Settle` | yes, `by` | yes, `by` | party check, not lapsed, both `fetch`, both owners, two `exercise Transfer`: same; native checks each owner as it reads |
| `Swap.Cancel` | yes, `by` | yes, `by` | party check: same |

## What one side has and the other does not

| Item | Compiled | Native |
|---|---|---|
| `Archive` choice | the compiler adds it to all four templates: consuming, controlled by the signatories, body `pure ()` | absent. A ledger loading these packages must accept it or refuse it by name |
| Declared amount | no slot | `Template::amount` (`Iou`, `Proposal`), read by delegation limits |
| Reassigners | no slot | `Template::reassigners` (`Iou`: the owner; others: none) |
| Contract keys, interface instances | none in these four | not in the model |
| Choice observers | `[]` on every choice | not in the model |
| Rejection reason | an exception or failure carrying a text | a closed set of codes (`E_CHOICE_FAILED`, `E_BAD_ARGS`) |
