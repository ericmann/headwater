# Tour file

`hw tour build` resolves the storyboard (`storyboard.toml`) against one real run and writes
`tour.json`. A video tool reads that file and nothing else. Rendering, audio and video are not
part of this repository: the owner makes the cut afterwards from `tour.json`.

```sh
./scripts/tour.sh                      # runs the scenarios, a benchmark, then:
hw tour build --storyboard docs/video/storyboard.toml --transcripts out/transcripts \
              --bench out/bench/results.json --claims docs/CLAIMS.md -o out/tour/tour.json
hw tour check --storyboard docs/video/storyboard.toml --claims docs/CLAIMS.md
```

`hw tour check` is the static half and needs no run. `hw tour build` applies every rule of the
check first, then resolves. It fails, naming the scene and the reference, on an unresolved
placeholder or reference, an unknown claim, a digit in the narration, a missing transcript, or a
referenced assertion that did not hold, and it writes nothing when it fails.

## The storyboard

`[placeholders]` maps a lowercase name to where its value comes from: `{ claim = "C-nn" }`
(the value of that claim in this run's results, three significant figures, exact for a size) or
`{ scenario = "S8", measured = "<name>" }` (the value the scenario's transcript printed under
that name). Each `[[scene]]` has an `id`, a `title`, one single-line `narration` with no digit
and `{name}` placeholders, the `claims` it relies on, and its `shows`.

## tour.json

The top level has these keys.

| key | meaning |
| --- | --- |
| `title` | the working title of the tour |
| `commit` | the commit the results were measured at, copied from `machine` |
| `machine` | the machine of the benchmark results, copied as it is |
| `scenes` | the nine scenes, in order |

`machine` carries the fields of the results file's machine section: `cpu_model`, `cores`,
`memory_bytes`, `kernel`, `container_cpu_limit`, `container_memory_limit`, `commit` and
`docker_server_version`. A video tool states the CPU model whenever it shows a throughput.

Each entry of `scenes` has these keys.

| key | meaning |
| --- | --- |
| `id` | the scene id: `problem`, `idea`, `once`, `time`, `authority`, `quantum-day`, `adversary`, `limits`, `run-it` |
| `title` | the scene's title, for a caption |
| `narration` | the narration with every placeholder replaced by its value; no brace is left |
| `claims` | the claims the scene relies on, each with an `id` and its `sentence` from the ledger |
| `shows` | what the scene puts on screen, in order |

Each entry of `claims` has `id` and `sentence`. Each entry of `shows` has a `kind` and a
`source`, and the keys of its kind.

| kind | extra keys | what a video tool does with it |
| --- | --- | --- |
| `transcript` | `holds`, `lines` | shows `lines` verbatim, one per row, as terminal text; `holds` is true, because a build fails on an assertion that did not hold |
| `bench` | `value`, `unit` | shows the number with its unit; for a throughput it also shows `machine.cpu_model` |
| `file` | `heading`, `text` | shows the heading and the text of a protocol section, as a document |

`source` names the assertion id (`S2-E1`), the benchmark key (`sizes.headwater-p256.envelope_bytes`)
or the file and section (`docs/protocol.md section 13`).
