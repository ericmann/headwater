# 00 — Preflight

Paste into a fresh Claude Code session started in an empty directory, for example `~/Projects/headwater`. The bundle's `docs/` directory should already be copied in.

```text
Project name: headwater

You are preparing this directory for a Kūkulu flight. You are not building the project. Do exactly the following and stop.

1. Confirm the working directory is not ~/Projects itself and contains docs/SPEC.md, docs/protocol.md, docs/scenarios.md and docs/NOTICE.txt. If any is missing, stop and say which.

2. If the project name on the first line of this prompt is not "headwater", list every place the name appears in docs/ (crate prefix hw-, binary hw, the word Headwater, tag prefix hw/, compose project name) and ask me before changing anything. Do not rename on your own.

3. Run `git init -b main` if this is not already a repository. Add a .gitignore containing: target/, out/, .kukulu/implement.lock, *.key, escrow.jsonl, .claude/settings.local.json. Do not ignore the rest of .kukulu/; Kūkulu commits its state there.

4. Check the host, and report each result on one line:
   - `docker version` and `docker compose version` both succeed for the current user.
   - `cargo --version` and `rustc --version` (the build itself runs in Docker, but the flight's verify commands run cargo on the host).
   - `cargo search` shows a current release of each of: ml-dsa, slh-dsa, ml-kem, p256, ed25519-dalek, x25519-dalek, fn-dsa, chacha20poly1305, sha3, axum, tokio. Print the versions. Do not add them to anything.
   - Free disk space in this directory is above 10 GB.

5. In a temporary directory outside this repository, create a throwaway cargo project that depends on ml-dsa, slh-dsa, ml-kem and p256 at the versions you found, and does one sign/verify or encapsulate/decapsulate round trip with each. Build and run it. Report whether it worked, the exact versions and feature flags you needed, and the time one SLH-DSA-SHA2-128s signature took. Delete the temporary directory. If a stable release would not build and a release candidate did, say so. Write nothing about this into the repository; the flight's own spike task records it.

6. Read docs/SPEC.md sections 3 and 7. For each pattern in section 3, tell me if it is not a valid single-line JavaScript regular expression. For each command in section 7, tell me if it could exit zero on failure. Report only; do not edit the spec.

7. If docs/prior/multisig/ exists, list its files and remind me that committing it publishes it. Wait for my yes before step 8.

8. Commit everything on main as "docs: specification, protocol and scenarios". Do not create any other file. Do not write a README, a LICENSE, a Cargo.toml or any source file; the first task of the flight does that.

9. Print the checklist from the end of the Kūkulu spec-writing guide and mark each line done or not done for this repository, with one line of evidence each. "Every command in section 7 runs, today, in a clean checkout" is expected to be not done, because the scaffold task creates the workspace; say that and name the commands that depend on files a task creates.

Do not start a flight.
```

Things to read in its report before going on:

- The SLH-DSA signing time. If it is over a second on your machine, expect the planner to take open question 2's fallback and run demo scenarios with ML-DSA-65 roots.
- Any release-candidate crate. The spec allows it; you may prefer to wait for a stable release.
- Anything it flags in step 6. Fix the spec by hand and amend the commit before the flight.
