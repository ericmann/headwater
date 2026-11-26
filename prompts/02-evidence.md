# 02 — Evidence for the blog series

Run after the flight's branch is merged, on the machine whose numbers you want to publish. Keep the blog drafts outside the repository (they are not part of the public repo) and give their path on the first line of the prompt.

```text
You are collecting evidence from a finished proof of concept and placing it into blog drafts. You do not write or reword prose.

Drafts directory: ../headwater-blog

Inputs: this repository at its current commit; the *.md drafts in the directory named above. Each draft contains slots of the form [[POC: <what goes here>]] and [[ERIC: <note to the author>]].

1. Record the commit hash, `uname -srm`, CPU model, core count, memory and `docker version --format '{{.Server.Version}}'`.

2. Run `./scripts/demo.sh all`. If any scenario fails, stop and report the failing ids and their transcripts. Do not fill any slot from a failed scenario.

3. Run `./scripts/bench.sh` three times. Keep all three out/bench/results.json files. For every number you later place, use the median of the three runs and note the spread if the highest and lowest differ by more than 10 percent.

4. For each [[POC: …]] slot:
   - find the transcript lines or benchmark values it asks for;
   - replace the slot with exactly that material: transcript excerpts as fenced code blocks, verbatim, trimmed only by removing whole lines; numbers as a table or inline figure with units;
   - add an HTML comment after it naming the source file, the scenario or measurement id, and the commit hash.
   If the proof of concept does not produce what a slot asks for, leave the slot in place and add it to your report. Never estimate, round beyond three significant figures, or fill a slot from the spec's expected value.

5. Do not touch [[ERIC: …]] slots or any sentence outside a slot. If a measured number contradicts a sentence in a draft (for example the draft says "about 129 bytes" and the measurement differs), do not edit the sentence. List the contradiction in your report with the file, the sentence and the measured value.

6. Write EVIDENCE.md in the drafts directory: machine description, commit, the three benchmark runs side by side, every slot filled (file, slot text, source), every slot left open, every contradiction.

7. Change nothing inside this repository and commit nothing.
```

The contradictions list is the useful part. Posts 3, 6 and 11 make predictions from arithmetic; this is where they meet measurements.
