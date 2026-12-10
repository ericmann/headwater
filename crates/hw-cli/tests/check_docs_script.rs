// SPDX-License-Identifier: Apache-2.0

//! `scripts/check-docs.sh` against a fake `docker` and a fake `npx`: nothing is pulled and
//! no diagram is rendered. A block "does not render" when its text contains `BROKEN`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn executable(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    log: PathBuf,
}

/// The fake renderer: finds the `.mmd` it was given (`-i`), maps `/data` to the directory
/// mounted with `-v`, fails when the diagram holds BROKEN, and logs what it was asked.
const RENDER: &str = "\
input=\"\"\n\
host=\"\"\n\
args=(\"$@\")\n\
for ((i = 0; i < ${#args[@]}; i++)); do\n\
  case \"${args[$i]}\" in\n\
    -i) input=\"${args[$((i + 1))]}\" ;;\n\
    -v) host=\"${args[$((i + 1))]%%:*}\" ;;\n\
  esac\n\
done\n\
case \"$input\" in /data/*) input=\"$host/${input#/data/}\" ;; esac\n\
if grep -q BROKEN \"$input\"; then\n\
  echo \"Parse error in $input\" >&2\n\
  exit 1\n\
fi\n\
exit 0\n";

fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::create_dir_all(root.join("docs/guide")).unwrap();
    std::fs::create_dir_all(root.join("docs/flights")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/check-docs.sh"),
        root.join("scripts/check-docs.sh"),
    )
    .unwrap();
    let bin = tempfile::tempdir().unwrap();
    // `docker run --entrypoint` is the probe; FAKE_DOCKER_PROBE_FAIL=1 makes it fail.
    executable(
        &bin.path().join("docker"),
        &format!(
            "#!/usr/bin/env bash\n\
             echo \"docker $*\" >> \"$FAKE_STEP_LOG\"\n\
             if [[ \" $* \" == *\" --entrypoint \"* ]]; then\n\
               [ \"${{FAKE_DOCKER_PROBE_FAIL:-}}\" = 1 ] && exit 1\n\
               exit 0\n\
             fi\n\
             {RENDER}"
        ),
    );
    executable(
        &bin.path().join("npx"),
        &format!(
            "#!/usr/bin/env bash\n\
             echo \"npx $*\" >> \"$FAKE_STEP_LOG\"\n\
             {RENDER}"
        ),
    );
    let log = root.join("steps.log");
    Checkout { dir, bin, log }
}

impl Checkout {
    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.root().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// One figure source, which a run without file arguments requires.
    fn figure(&self) {
        self.write("docs/figures/one.mmd", "flowchart LR\n  f --> g\n");
    }

    fn run(&self, args: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Command::new("bash")
            .arg(self.root().join("scripts/check-docs.sh"))
            .args(args)
            .current_dir(self.root())
            .env("PATH", path)
            .env("FAKE_STEP_LOG", &self.log)
            .output()
            .unwrap()
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn diagram(body: &str) -> String {
    format!("```mermaid\n{body}\n```\n")
}

#[test]
fn passes_when_every_block_renders() {
    let c = checkout();
    c.write(
        "docs/a.md",
        &format!(
            "# A\n\n{}\nText.\n\n{}",
            diagram("flowchart LR\n  a --> b"),
            diagram("stateDiagram-v2\n  [*] --> x")
        ),
    );
    c.write(
        "README.md",
        &format!("# R\n\n{}", diagram("flowchart LR\n  r --> s")),
    );
    // A diagram under docs/flights/ is not looked at, and a block of another language is not a diagram.
    c.write("docs/flights/old.md", &diagram("BROKEN"));
    c.write("docs/b.md", "# B\n\n```text\nBROKEN\n```\n");
    c.figure();
    let o = c.run(&[]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("4 block(s), 0 failed"),
        "{}",
        stderr(&o)
    );
    // Each block was rendered once, by the container runner.
    let renders = c.calls().iter().filter(|l| l.contains("-i /data/")).count();
    assert_eq!(renders, 4, "{:?}", c.calls());
    assert!(
        c.calls().iter().all(|l| !l.starts_with("npx")),
        "{:?}",
        c.calls()
    );
}

#[test]
fn fails_and_names_the_block_that_does_not_render() {
    let c = checkout();
    c.write(
        "docs/a.md",
        &format!(
            "# A\n\n{}\n{}\n{}",
            diagram("flowchart LR\n  a --> b"),
            diagram("sequenceDiagram\n  BROKEN"),
            diagram("flowchart LR\n  c --> d")
        ),
    );
    c.figure();
    let o = c.run(&[]);
    assert!(!o.status.success());
    let err = stderr(&o);
    assert!(err.contains("docs/a.md block 2 does not render"), "{err}");
    assert!(!err.contains("docs/a.md block 1 does not render"), "{err}");
    assert!(!err.contains("docs/a.md block 3 does not render"), "{err}");
    assert!(err.contains("4 block(s), 1 failed"), "{err}");
    // Every block was still tried: the failure of one does not hide another.
    let renders = c.calls().iter().filter(|l| l.contains("-i /data/")).count();
    assert_eq!(renders, 4);
    // Files named on the command line are the only ones read.
    c.write("docs/ok.md", &diagram("flowchart LR\n  x --> y"));
    let o = c.run(&["docs/ok.md"]);
    assert!(o.status.success(), "{}", stderr(&o));
}

#[test]
fn fails_when_no_block_is_found() {
    let c = checkout();
    c.write("docs/a.md", "# A\n\nNo diagram here.\n");
    c.write("README.md", "# R\n");
    let o = c.run(&[]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("no mermaid block"), "{}", stderr(&o));
    assert!(c.calls().is_empty(), "nothing was run: {:?}", c.calls());
    // A file that does not exist is an error too.
    let o = c.run(&["docs/missing.md"]);
    assert!(!o.status.success());
}

#[test]
fn falls_back_to_npx_and_says_so() {
    let c = checkout();
    c.write("docs/a.md", &diagram("flowchart LR\n  a --> b"));
    c.figure();
    let o = Command::new("bash")
        .arg(c.root().join("scripts/check-docs.sh"))
        .current_dir(c.root())
        .env(
            "PATH",
            format!(
                "{}:{}",
                c.bin.path().display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .env("FAKE_STEP_LOG", &c.log)
        .env("FAKE_DOCKER_PROBE_FAIL", "1")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", stderr(&o));
    let err = stderr(&o);
    assert!(err.contains("falling back to npx"), "{err}");
    assert!(
        err.contains("runner: npx @mermaid-js/mermaid-cli@"),
        "{err}"
    );
    let calls = c.calls();
    assert!(
        calls
            .iter()
            .any(|l| l.starts_with("npx --yes @mermaid-js/mermaid-cli@")),
        "{calls:?}"
    );
    // --runner forces a path: npx without trying docker, container without falling back.
    let c = checkout();
    c.write("docs/a.md", &diagram("flowchart LR\n  a --> b"));
    c.figure();
    let o = c.run(&["--runner", "npx"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(
        c.calls().iter().all(|l| l.starts_with("npx")),
        "{:?}",
        c.calls()
    );
    let c = checkout();
    c.write("docs/a.md", &diagram("flowchart LR\n  a --> b"));
    c.figure();
    let o = c.run(&["--runner", "container"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(
        c.calls().iter().all(|l| l.starts_with("docker")),
        "{:?}",
        c.calls()
    );
    // An unknown runner is a usage error.
    assert_eq!(c.run(&["--runner", "podman"]).status.code(), Some(2));
    assert_eq!(c.run(&["--runner"]).status.code(), Some(2));
}

#[test]
fn image_is_pinned_by_digest() {
    let text = std::fs::read_to_string(repo_root().join("scripts/check-docs.sh")).unwrap();
    let image = text
        .lines()
        .find_map(|l| l.strip_prefix("MERMAID_IMAGE=\""))
        .and_then(|l| l.strip_suffix('"'))
        .expect("MERMAID_IMAGE is set");
    let (name, digest) = image.split_once("@sha256:").expect("a digest, not a tag");
    assert!(!name.is_empty() && !name.contains(':'), "{name}");
    assert_eq!(digest.len(), 64);
    assert!(digest.chars().all(|c| c.is_ascii_hexdigit()), "{digest}");
    // One version for both runners.
    let version = text
        .lines()
        .find_map(|l| l.strip_prefix("MERMAID_CLI_VERSION=\""))
        .and_then(|l| l.strip_suffix('"'))
        .expect("MERMAID_CLI_VERSION is set");
    assert!(
        version.split('.').count() == 3 && version.split('.').all(|p| p.parse::<u32>().is_ok())
    );
    assert!(text.contains("@mermaid-js/mermaid-cli@$MERMAID_CLI_VERSION"));
    assert!(!text.contains("mermaid-cli@latest"));
}

#[test]
fn script_starts_with_strict_mode() {
    let text = std::fs::read_to_string(repo_root().join("scripts/check-docs.sh")).unwrap();
    let first = text.lines().find(|l| !l.is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
    assert!(text.starts_with("#!/usr/bin/env bash\n"));
}

#[test]
fn figure_sources_are_parsed() {
    let c = checkout();
    c.write("docs/a.md", &diagram("flowchart LR\n  a --> b"));
    c.write("docs/figures/good.mmd", "flowchart LR\n  a --> b\n");
    c.write("docs/figures/bad.mmd", "sequenceDiagram\n  BROKEN\n");
    // The whole file is one diagram, without a fence, in the default run.
    let o = c.run(&[]);
    assert!(!o.status.success());
    let err = stderr(&o);
    assert!(
        err.contains("docs/figures/bad.mmd does not render"),
        "{err}"
    );
    assert!(!err.contains("good.mmd does not render"), "{err}");
    assert!(err.contains("3 block(s), 1 failed"), "{err}");
    // And when named on the command line.
    let o = c.run(&["docs/figures/good.mmd"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("1 block(s), 0 failed"),
        "{}",
        stderr(&o)
    );
    let o = c.run(&["docs/figures/good.mmd", "docs/figures/bad.mmd"]);
    assert!(!o.status.success());
}

#[test]
fn fails_when_no_figure_source_is_found() {
    let c = checkout();
    c.write("docs/a.md", &diagram("flowchart LR\n  a --> b"));
    // A Markdown file there is not a figure source.
    c.write("docs/figures/README.md", "# Figures\n");
    let o = c.run(&[]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("no figure source"), "{}", stderr(&o));
    assert!(c.calls().is_empty(), "nothing was run: {:?}", c.calls());
}

const FIGURES: [&str; 7] = [
    "accumulating-authorization",
    "algorithm-sunset",
    "identity-and-lanes",
    "network-topology",
    "quantum-day-staggered",
    "reassignment",
    "submission-lifecycle",
];
const MAX_NODES: usize = 12;
const MAX_PARTICIPANTS: usize = 7;
const MAX_LABEL_WORDS: usize = 5;

/// The label of `id["label"]`, as `(id, label)`.
fn declared(text: &str) -> Option<(&str, &str)> {
    let (id, rest) = text.split_once("[\"")?;
    let label = rest.strip_suffix("\"]")?;
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric())).then_some((id, label))
}

/// Read one figure source with a deliberately narrow grammar, so that nothing escapes the
/// count: every line is a known form and every endpoint is declared. Returns the number of
/// nodes or participants, the limit on it, and every label.
fn read_figure(name: &str, text: &str) -> (usize, usize, Vec<String>) {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !(l.starts_with("%%") && !l.starts_with("%%{")));
    let header = lines.next().expect("a diagram");
    let sequence = header == "sequenceDiagram";
    assert!(
        sequence || ["flowchart LR", "flowchart TB"].contains(&header),
        "{name}: {header}"
    );
    let mut ids = Vec::new();
    let mut groups = Vec::new();
    let mut used = Vec::new();
    let mut labels = Vec::new();
    for line in lines {
        let bad = || -> ! { panic!("{name}: a line the print rules do not allow: {line}") };
        if line == "end" {
        } else if sequence {
            if let Some(rest) = line.strip_prefix("participant ") {
                let (id, label) = rest.split_once(" as ").unwrap_or_else(|| bad());
                ids.push(id.to_string());
                labels.push(label.to_string());
            } else if let Some(rest) = line.strip_prefix("Note over ") {
                let (over, label) = rest.split_once(": ").unwrap_or_else(|| bad());
                used.extend(over.split(',').map(|s| s.trim().to_string()));
                labels.push(label.to_string());
            } else if let Some(label) = ["alt ", "else ", "opt "]
                .iter()
                .find_map(|p| line.strip_prefix(p))
            {
                labels.push(label.to_string());
            } else {
                let (ends, label) = line.split_once(": ").unwrap_or_else(|| bad());
                let (from, to) = ends
                    .split_once("-->>")
                    .or_else(|| ends.split_once("->>"))
                    .unwrap_or_else(|| bad());
                used.extend([from.to_string(), to.to_string()]);
                labels.push(label.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("subgraph ") {
            let (id, label) = declared(rest).unwrap_or_else(|| bad());
            groups.push(id.to_string());
            labels.push(label.to_string());
        } else if let Some((id, label)) = declared(line) {
            ids.push(id.to_string());
            labels.push(label.to_string());
        } else {
            let words: Vec<&str> = line.splitn(3, ' ').collect();
            let [from, arrow, rest] = words[..] else {
                bad()
            };
            assert!(["-->", "---", "-.->"].iter().any(|a| arrow.starts_with(a)));
            let to = match arrow.split_once('|') {
                // `a -->|"label"| b`: the label may hold spaces.
                Some(_) => {
                    let (_, tail) = line.split_once("|\"").unwrap_or_else(|| bad());
                    let (label, to) = tail.split_once("\"| ").unwrap_or_else(|| bad());
                    labels.push(label.to_string());
                    to
                }
                None => rest,
            };
            used.extend([from.to_string(), to.to_string()]);
        }
    }
    for id in used {
        assert!(
            ids.contains(&id) || groups.contains(&id),
            "{name}: {id} is used and not declared"
        );
    }
    let limit = if sequence {
        MAX_PARTICIPANTS
    } else {
        MAX_NODES
    };
    (ids.len(), limit, labels)
}

#[test]
fn figure_sources_respect_the_print_rules() {
    let dir = repo_root().join("docs/figures");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "mmd"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, FIGURES);
    let index = std::fs::read_to_string(dir.join("README.md")).unwrap();
    for name in names {
        let text = std::fs::read_to_string(dir.join(format!("{name}.mmd"))).unwrap();
        let (count, limit, labels) = read_figure(&name, &text);
        assert!(count >= 2 && count <= limit, "{name}: {count} of {limit}");
        assert!(!labels.is_empty(), "{name}");
        for label in labels {
            assert!(
                label.split_whitespace().count() <= MAX_LABEL_WORDS && !label.contains("<br"),
                "{name}: label of more than {MAX_LABEL_WORDS} words: {label}"
            );
        }
        // The grammar above admits no `style`, `classDef`, `linkStyle`, `rect` or init
        // directive, so no colour or theme can carry meaning.
        assert!(!text.contains("%%{"), "{name}: an init directive");
        assert!(!text.contains(":::"), "{name}: a node class");
        assert!(
            index.contains(&format!("`{name}.mmd`")),
            "README.md does not list {name}"
        );
    }
}
