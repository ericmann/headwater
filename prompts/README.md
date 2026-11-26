# Flight prompts

Run in this order. Each file is one prompt for one Claude Code session, started in the project directory (never from the root of `~/Projects`).

| File | Session | What it does |
|---|---|---|
| `00-preflight.md` | Interactive, a few minutes | Creates the repo, checks Docker and the crates, commits the spec on `main` |
| `01-flight.md` | Unattended | Starts and babysits `/kukulu:go-flight` for the proof of concept |
| `02-evidence.md` | Interactive, after the flight merges | Runs the demos and benchmarks on the target machine and fills the `[[POC: …]]` slots in the blog drafts |
| `03-spec-review.md` | Optional, before `01` | A second model reads the spec cold and reports ambiguities, without editing |

Before `00`:

- Decide the name. "Headwater" is a placeholder; the preflight prompt takes the name as its first line.
- If you want the planner to see your earlier multisig prototype, copy it to `docs/prior/multisig/` before the flight. It will be committed to a public repo, so only do this if you are happy to publish it. Otherwise leave the directory out and the spec's own `Treasury`/`Proposal` stands.
- The flight needs `docker compose` on the host. The compose scenarios are an `exclusive` verify command with a 30-minute timeout.
