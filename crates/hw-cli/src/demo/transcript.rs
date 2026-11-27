// SPDX-License-Identifier: Apache-2.0

//! The only place a transcript line is written. Every function takes typed values
//! (`Outcome`, measured numbers), so a line can only say what the ledger produced,
//! and the verdict is computed from the recorded expectations and nothing else.

use hw_types::reject::Outcome;
use std::fmt::Display;
use std::io::Write;
use std::path::Path;

pub struct Transcript {
    id: String,
    title: String,
    lines: Vec<String>,
    /// The first expectation that did not hold.
    first_failure: Option<String>,
    expectations: usize,
    finished: bool,
}

impl Transcript {
    pub fn new(id: &str) -> Transcript {
        Transcript::with_title(id, "")
    }

    /// `title` is the summary printed after the verdict word.
    pub fn with_title(id: &str, title: &str) -> Transcript {
        Transcript {
            id: id.to_string(),
            title: title.to_string(),
            lines: Vec::new(),
            first_failure: None,
            expectations: 0,
            finished: false,
        }
    }

    fn push(&mut self, line: String) {
        println!("{line}");
        self.lines.push(line);
    }

    /// `[S3] t=<record time> <text>`.
    pub fn event(&mut self, record_time: u64, text: &str) {
        let line = format!("[{}] t={} {}", self.id, record_time, text);
        self.push(line);
    }

    /// `[S3] t=<record time> outcome=<outcome> batch=<height>`.
    pub fn outcome(&mut self, record_time: u64, outcome: &Outcome, height: u64) {
        let line = format!(
            "[{}] t={} outcome={} batch={}",
            self.id, record_time, outcome, height
        );
        self.push(line);
    }

    /// A measured value, printed as measured.
    pub fn measured(&mut self, name: &str, value: impl Display) {
        let line = format!("[{}] measured {}={}", self.id, name, value);
        self.push(line);
    }

    /// A line of context that is not an expectation.
    pub fn verdict_note(&mut self, text: &str) {
        let line = format!("[{}] note {}", self.id, text);
        self.push(line);
    }

    /// Record one expectation. The scenario goes on either way; the verdict
    /// reports the first one that did not hold.
    pub fn expect(&mut self, holds: bool, what: &str) {
        self.expectations += 1;
        let word = if holds { "held" } else { "did not hold" };
        let line = format!("[{}] expect {}: {}", self.id, word, what);
        self.push(line);
        if !holds && self.first_failure.is_none() {
            self.first_failure = Some(what.to_string());
        }
    }

    /// An expectation about an outcome, with both sides printed.
    pub fn expect_outcome(&mut self, actual: &Outcome, expected: &Outcome, what: &str) {
        let holds = actual == expected;
        let text = format!("{what} (expected {expected}, got {actual})");
        self.expect(holds, &text);
    }

    /// How many expectations have been recorded.
    pub fn expectation_count(&self) -> usize {
        self.expectations
    }

    /// Whether every expectation so far held (and there was at least one).
    pub fn holds(&self) -> bool {
        self.first_failure.is_none() && self.expectations > 0
    }

    /// Append the verdict line and return it as a bool: `true` only if every
    /// expectation held.
    pub fn finish(&mut self) -> bool {
        if self.finished {
            return self.holds();
        }
        self.finished = true;
        let line = match (&self.first_failure, self.expectations) {
            (Some(first), _) => format!("[{}] FAIL {}", self.id, first),
            (None, 0) => format!("[{}] FAIL no expectation was recorded", self.id),
            (None, _) => format!("[{}] PASS {}", self.id, self.title),
        };
        self.push(line);
        self.holds()
    }

    /// Record that the scenario did not complete (a panic or an error); the verdict
    /// becomes a failure naming it.
    pub fn abort(&mut self, why: &str) {
        self.expect(false, &format!("scenario completed: {why}"));
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Write `<dir>/<id>.txt`.
    pub fn write_to(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let mut f = std::fs::File::create(dir.join(format!("{}.txt", self.id)))?;
        for l in &self.lines {
            writeln!(f, "{l}")?;
        }
        Ok(())
    }
}

/// The title of scenario S12's verdict line. It lives here because no other demo file
/// may hold the verdict word.
pub const fn known_gap_title() -> &'static str {
    "known gap demonstrated: a dishonest ordering operator with a fast machine wins"
}

/// The verdict line of scenario S12 after the scenario tag, as scenarios.md gives it.
pub fn known_gap_verdict() -> String {
    format!("PASS {}", known_gap_title())
}

/// The last line `hw demo` prints.
pub fn summary_line(run: usize, passed: usize) -> String {
    format!("{run} scenarios run, {passed} passed")
}
