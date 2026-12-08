// SPDX-License-Identifier: Apache-2.0

//! `scripts/fresh-clone.sh` in a throwaway git repository whose `scripts/preflight.sh` is a
//! stub: it fails when a file named `marker` is in its directory and logs where it ran and
//! with which arguments. No real preflight runs.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        // A throwaway commit: the host's signing setup is no part of this test.
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A stub preflight: logs `<pwd> <args>`, fails when `marker` exists, else prints a PASS line
/// and exits with `FAKE_PREFLIGHT_STATUS` (default 0).
const STUB: &str = "\
#!/usr/bin/env bash\n\
echo \"$(pwd) $*\" >> \"$FAKE_LOG\"\n\
if [ -e marker ]; then\n\
  echo 'preflight: FAIL marker'\n\
  exit 1\n\
fi\n\
echo 'preflight: PASS'\n\
exit \"${FAKE_PREFLIGHT_STATUS:-0}\"\n";

struct Repo {
    dir: tempfile::TempDir,
    tmp: tempfile::TempDir,
    log: PathBuf,
}

fn repo(with_preflight: bool) -> Repo {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    git(&root, &["init", "--quiet", "-b", "main"]);
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/fresh-clone.sh"),
        root.join("scripts/fresh-clone.sh"),
    )
    .unwrap();
    if with_preflight {
        let p = root.join("scripts/preflight.sh");
        std::fs::write(&p, STUB).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    } else {
        std::fs::write(root.join("scripts/other.sh"), "#!/usr/bin/env bash\n").unwrap();
    }
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "--quiet", "-m", "stub"]);
    let log = root.join("..").join(format!(
        "fresh-clone-{}.log",
        root.file_name().unwrap().to_string_lossy()
    ));
    let tmp = tempfile::tempdir().unwrap();
    Repo { dir, tmp, log }
}

impl Repo {
    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn run(&self, args: &[&str], status: &str) -> Output {
        Command::new("bash")
            .arg(self.root().join("scripts/fresh-clone.sh"))
            .args(args)
            .current_dir(self.root())
            .env("TMPDIR", self.tmp.path())
            .env("FAKE_LOG", &self.log)
            .env("FAKE_PREFLIGHT_STATUS", status)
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

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.log);
    }
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn untracked_files_do_not_reach_the_clone() {
    let r = repo(true);
    std::fs::write(r.root().join("marker"), "x").unwrap();
    let out = r.run(&[], "0");
    assert!(
        out.status.success(),
        "{}{}",
        stdout(&out),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout(&out).contains("preflight: PASS"));
    // The script says the tree is dirty, and preflight ran in a directory that is not the
    // working tree.
    assert!(String::from_utf8_lossy(&out.stderr).contains("not in the clone"));
    let calls = r.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(!calls[0].starts_with(&r.root().to_string_lossy().to_string()));
    // The same working tree run directly would fail on the marker.
    let direct = Command::new("bash")
        .arg("scripts/preflight.sh")
        .current_dir(r.root())
        .env("FAKE_LOG", &r.log)
        .output()
        .unwrap();
    assert!(!direct.status.success());
}

#[test]
fn exits_with_the_status_of_preflight_in_the_clone() {
    let r = repo(true);
    let out = r.run(&[], "3");
    assert_eq!(out.status.code(), Some(3));
    let text = stdout(&out);
    assert!(text.contains("fresh-clone: commit "));
    assert!(text.contains("last preflight line: preflight: PASS"));
    let ok = r.run(&[], "0");
    assert_eq!(ok.status.code(), Some(0));
}

#[test]
fn arguments_are_passed_to_preflight() {
    let r = repo(true);
    let out = r.run(&["--quick", "--no-docker"], "0");
    assert!(out.status.success());
    let calls = r.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].ends_with(" --quick --no-docker"), "{calls:?}");
}

#[test]
fn fails_when_the_clone_has_no_preflight() {
    let r = repo(false);
    let out = r.run(&[], "0");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no scripts/preflight.sh"));
    assert!(r.calls().is_empty());
}

#[test]
fn removes_the_clone_afterwards() {
    let r = repo(true);
    for status in ["0", "5"] {
        r.run(&[], status);
        let left: Vec<_> = std::fs::read_dir(r.tmp.path()).unwrap().collect();
        assert!(
            left.is_empty(),
            "left behind after status {status}: {left:?}"
        );
    }
    let no_preflight = repo(false);
    no_preflight.run(&[], "0");
    assert_eq!(
        std::fs::read_dir(no_preflight.tmp.path()).unwrap().count(),
        0
    );
}

#[test]
fn script_starts_with_strict_mode() {
    let text = std::fs::read_to_string(repo_root().join("scripts/fresh-clone.sh")).unwrap();
    assert!(text.starts_with("#!/usr/bin/env bash\n"));
    let first = text.lines().find(|l| !l.is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
    let mode = std::fs::metadata(repo_root().join("scripts/fresh-clone.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_ne!(mode & 0o111, 0, "the script is executable");
}
