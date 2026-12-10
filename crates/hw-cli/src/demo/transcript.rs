// SPDX-License-Identifier: Apache-2.0

//! The only place a transcript line is written. Every function takes typed values
//! (`Outcome`, measured numbers), so a line can only say what the ledger produced,
//! and the verdict is computed from the recorded expectations and nothing else.

use hw_types::reject::Outcome;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt::Display;
use std::io::Write;
use std::path::Path;

/// What one transcript line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Event,
    Outcome,
    Measured,
    Note,
    /// An un-numbered expectation.
    Check,
    /// A numbered expectation (it has an assertion id).
    Assertion,
    Verdict,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Event => "event",
            EventKind::Outcome => "outcome",
            EventKind::Measured => "measured",
            EventKind::Note => "note",
            EventKind::Check => "check",
            EventKind::Assertion => "assertion",
            EventKind::Verdict => "verdict",
        }
    }
}

/// One line of the transcript and the typed values it was written from.
#[derive(Clone, Debug)]
pub struct Event {
    pub seq: usize,
    pub kind: EventKind,
    /// The exact text line.
    pub line: String,
    pub assertion: Option<String>,
    pub holds: Option<bool>,
    pub record_time: Option<u64>,
    pub outcome: Option<Outcome>,
    pub expected: Option<Outcome>,
    pub batch: Option<u64>,
    pub name: Option<String>,
    pub value: Option<String>,
    /// For `event` lines: the text after the record time.
    pub text: Option<String>,
    /// For measured values: `count`, `text`, `stable`, `time`, `duration` or `id`.
    pub value_kind: Option<String>,
    /// For measured ids: the kind of id.
    pub id_kind: Option<IdKind>,
    /// For measured durations: the unit, possibly empty.
    pub unit: Option<String>,
    /// The line differs between runs of the same scenario in different environments;
    /// the normaliser drops it.
    pub env_dependent: bool,
}

/// The kinds of identifier a transcript may print; each is numbered separately when
/// normalised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdKind {
    Lane,
    Party,
    Contract,
    Submission,
    Digest,
    Key,
    Nonce,
}

impl IdKind {
    pub fn as_str(self) -> &'static str {
        match self {
            IdKind::Lane => "lane",
            IdKind::Party => "party",
            IdKind::Contract => "contract",
            IdKind::Submission => "submission",
            IdKind::Digest => "digest",
            IdKind::Key => "key",
            IdKind::Nonce => "nonce",
        }
    }
}

impl Event {
    fn new(kind: EventKind, line: String) -> Event {
        Event {
            seq: 0,
            kind,
            line,
            assertion: None,
            holds: None,
            record_time: None,
            outcome: None,
            expected: None,
            batch: None,
            name: None,
            value: None,
            text: None,
            value_kind: None,
            id_kind: None,
            unit: None,
            env_dependent: false,
        }
    }
}

pub struct Transcript {
    id: String,
    title: String,
    events: Vec<Event>,
    /// The first expectation that did not hold: its assertion id, if numbered, and text.
    first_failure: Option<(Option<String>, String)>,
    expectations: usize,
    finished: bool,
    /// The assertion ids the scenario registered.
    registered: Vec<String>,
    /// Greater than zero while inside `env_dependent`.
    env_depth: usize,
    /// Files written beside the transcript, as `<id>.<name>`.
    attachments: Vec<(String, String)>,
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
            events: Vec::new(),
            first_failure: None,
            expectations: 0,
            finished: false,
            registered: Vec::new(),
            env_depth: 0,
            attachments: Vec::new(),
        }
    }

    /// Record the assertion ids the scenario declares.
    pub fn register_assertions(&mut self, ids: &[&str]) {
        self.registered = ids.iter().map(|s| s.to_string()).collect();
    }

    pub fn registered_assertions(&self) -> &[String] {
        &self.registered
    }

    fn push(&mut self, mut event: Event) {
        println!("{}", event.line);
        event.seq = self.events.len();
        event.env_dependent = self.env_depth > 0;
        self.events.push(event);
    }

    /// `[S3] t=<record time> <text>`.
    pub fn event(&mut self, record_time: u64, text: &str) {
        let line = format!("[{}] t={} {}", self.id, record_time, text);
        let mut e = Event::new(EventKind::Event, line);
        e.record_time = Some(record_time);
        e.text = Some(text.to_string());
        self.push(e);
    }

    /// `[S3] t=<record time> outcome=<outcome> batch=<height>`.
    pub fn outcome(&mut self, record_time: u64, outcome: &Outcome, height: u64) {
        let line = format!(
            "[{}] t={} outcome={} batch={}",
            self.id, record_time, outcome, height
        );
        let mut e = Event::new(EventKind::Outcome, line);
        e.record_time = Some(record_time);
        e.outcome = Some(*outcome);
        e.batch = Some(height);
        self.push(e);
    }

    fn measured_event(&mut self, name: &str, value: String, kind: &str) -> Event {
        let line = format!("[{}] measured {}={}", self.id, name, value);
        let mut e = Event::new(EventKind::Measured, line);
        e.name = Some(name.to_string());
        e.value = Some(value);
        e.value_kind = Some(kind.to_string());
        e
    }

    /// A measured value that is the same on every run, printed and normalised as
    /// measured. Anything that varies uses one of the typed methods below.
    pub fn measured(&mut self, name: &str, value: impl Display) {
        let e = self.measured_event(name, value.to_string(), "stable");
        self.push(e);
    }

    /// A stable count.
    pub fn measured_count(&mut self, name: &str, value: u64) {
        let e = self.measured_event(name, value.to_string(), "count");
        self.push(e);
    }

    /// A stable piece of text, printed and normalised verbatim.
    pub fn measured_text(&mut self, name: &str, value: &str) {
        let e = self.measured_event(name, value.to_string(), "text");
        self.push(e);
    }

    /// A record time or clock reading in microseconds.
    pub fn measured_time(&mut self, name: &str, micros: u64) {
        let mut e = self.measured_event(name, micros.to_string(), "time");
        e.record_time = Some(micros);
        self.push(e);
    }

    /// Anything timed: `value` followed directly by `unit` (which may be empty).
    pub fn measured_duration(&mut self, name: &str, value: impl Display, unit: &str) {
        let mut e = self.measured_event(name, format!("{value}{unit}"), "duration");
        e.unit = Some(unit.to_string());
        self.push(e);
    }

    /// An identifier, printed as lowercase hex.
    pub fn measured_id(&mut self, name: &str, kind: IdKind, bytes: &[u8]) {
        let mut e = self.measured_event(name, hw_types::hexfmt::encode(bytes), "id");
        e.id_kind = Some(kind);
        self.push(e);
    }

    /// Run `f`; every event it pushes is marked environment-dependent.
    pub fn env_dependent(&mut self, f: impl FnOnce(&mut Transcript)) {
        self.env_depth += 1;
        f(self);
        self.env_depth -= 1;
    }

    /// A line of context that is not an expectation.
    pub fn verdict_note(&mut self, text: &str) {
        let line = format!("[{}] note {}", self.id, text);
        self.push(Event::new(EventKind::Note, line));
    }

    fn record(&mut self, id: Option<&str>, holds: bool, what: &str, mut e: Event) {
        self.expectations += 1;
        e.holds = Some(holds);
        e.assertion = id.map(str::to_string);
        self.push(e);
        if !holds && self.first_failure.is_none() {
            self.first_failure = Some((id.map(str::to_string), what.to_string()));
        }
    }

    /// Record one un-numbered expectation. The scenario goes on either way; the
    /// verdict reports the first one that did not hold.
    pub fn expect(&mut self, holds: bool, what: &str) {
        let word = if holds { "held" } else { "did not hold" };
        let line = format!("[{}] expect {}: {}", self.id, word, what);
        self.record(None, holds, what, Event::new(EventKind::Check, line));
    }

    /// An un-numbered expectation about an outcome, with both sides printed.
    pub fn expect_outcome(&mut self, actual: &Outcome, expected: &Outcome, what: &str) {
        let holds = actual == expected;
        let text = format!("{what} (expected {expected}, got {actual})");
        let word = if holds { "held" } else { "did not hold" };
        let line = format!("[{}] expect {}: {}", self.id, word, text);
        let mut e = Event::new(EventKind::Check, line);
        e.outcome = Some(*actual);
        e.expected = Some(*expected);
        self.record(None, holds, &text, e);
    }

    /// A numbered expectation: `[S3] assert S3-E1 held: <what>`.
    pub fn assert_that(&mut self, id: &str, holds: bool, what: &str) {
        let word = if holds { "held" } else { "did not hold" };
        let line = format!("[{}] assert {} {}: {}", self.id, id, word, what);
        self.record(
            Some(id),
            holds,
            what,
            Event::new(EventKind::Assertion, line),
        );
    }

    /// A numbered expectation about an outcome, with both sides printed.
    pub fn assert_outcome(&mut self, id: &str, actual: &Outcome, expected: &Outcome, what: &str) {
        let holds = actual == expected;
        let text = format!("{what} (expected {expected}, got {actual})");
        let word = if holds { "held" } else { "did not hold" };
        let line = format!("[{}] assert {} {}: {}", self.id, id, word, text);
        let mut e = Event::new(EventKind::Assertion, line);
        e.outcome = Some(*actual);
        e.expected = Some(*expected);
        self.record(Some(id), holds, &text, e);
    }

    /// How many expectations (numbered or not) have been recorded.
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
            (Some((Some(id), what)), _) => format!("[{}] FAIL {} {}", self.id, id, what),
            (Some((None, what)), _) => format!("[{}] FAIL {}", self.id, what),
            (None, 0) => format!("[{}] FAIL no expectation was recorded", self.id),
            (None, _) => format!("[{}] PASS {}", self.id, self.title),
        };
        let mut e = Event::new(EventKind::Verdict, line);
        e.holds = Some(self.holds());
        self.push(e);
        self.holds()
    }

    /// Record that the scenario did not complete (a panic or an error); the verdict
    /// becomes a failure naming it.
    pub fn abort(&mut self, why: &str) {
        self.expect(false, &format!("scenario completed: {why}"));
    }

    pub fn lines(&self) -> Vec<String> {
        self.events.iter().map(|e| e.line.clone()).collect()
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// The ids of the numbered expectations that did not hold, in order.
    pub fn failed_assertions(&self) -> Vec<String> {
        self.events
            .iter()
            .filter(|e| e.kind == EventKind::Assertion && e.holds == Some(false))
            .filter_map(|e| e.assertion.clone())
            .collect()
    }

    /// The distinct assertion ids used so far, in first-use order.
    pub fn assertions_seen(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for e in &self.events {
            if let Some(id) = &e.assertion
                && seen.insert(id.clone())
            {
                out.push(id.clone());
            }
        }
        out
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    fn event_json(&self, e: &Event) -> Value {
        let mut o = serde_json::Map::new();
        o.insert("seq".into(), json!(e.seq));
        o.insert("kind".into(), json!(e.kind.as_str()));
        o.insert("scenario".into(), json!(self.id));
        o.insert("line".into(), json!(e.line));
        if let Some(a) = &e.assertion {
            o.insert("assertion".into(), json!(a));
        }
        if let Some(h) = e.holds {
            o.insert("holds".into(), json!(h));
        }
        if let Some(t) = e.record_time {
            o.insert("record_time".into(), json!(t));
        }
        if let Some(out) = &e.outcome {
            o.insert("outcome".into(), json!(out.to_string()));
            o.insert("outcome_index".into(), json!(out.to_u8()));
        }
        if let Some(x) = &e.expected {
            o.insert("expected".into(), json!(x.to_string()));
        }
        if let Some(b) = e.batch {
            o.insert("batch".into(), json!(b));
        }
        if let Some(n) = &e.name {
            o.insert("name".into(), json!(n));
        }
        if let Some(v) = &e.value {
            o.insert("value".into(), json!(v));
        }
        if let Some(k) = &e.value_kind {
            o.insert("value_kind".into(), json!(k));
        }
        if let Some(k) = e.id_kind {
            o.insert("id_kind".into(), json!(k.as_str()));
        }
        if let Some(u) = &e.unit {
            o.insert("unit".into(), json!(u));
        }
        if let Some(t) = &e.text {
            o.insert("text".into(), json!(t));
        }
        if e.env_dependent {
            o.insert("env_dependent".into(), json!(true));
        }
        Value::Object(o)
    }

    /// The whole transcript as one JSON object.
    pub fn to_json(&self) -> Value {
        json!({
            "scenario": self.id,
            "title": self.title,
            "passed": self.holds(),
            "assertions": self.registered,
            "events": self.events.iter().map(|e| self.event_json(e)).collect::<Vec<_>>(),
        })
    }

    /// The stable text of this transcript: record times, batch heights, durations and
    /// ids replaced by numbered tokens, environment-dependent lines dropped.
    pub fn normalized(&self) -> Vec<String> {
        super::normalize::normalize(&self.id, &self.events)
    }

    /// Write `<dir>/<id>.txt`, `<dir>/<id>.json` and `<dir>/<id>.norm.txt`.
    /// Have `write_to` also write `content` as `<id>.<name>`: what a scenario observed,
    /// for a check that runs again without the environment.
    pub fn attach(&mut self, name: &str, content: String) {
        self.attachments.push((name.to_string(), content));
    }

    pub fn write_to(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let mut f = std::fs::File::create(dir.join(format!("{}.txt", self.id)))?;
        for e in &self.events {
            writeln!(f, "{}", e.line)?;
        }
        let mut j = std::fs::File::create(dir.join(format!("{}.json", self.id)))?;
        let text = serde_json::to_string_pretty(&self.to_json())
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        writeln!(j, "{text}")?;
        let mut n = std::fs::File::create(dir.join(format!("{}.norm.txt", self.id)))?;
        for line in self.normalized() {
            writeln!(n, "{line}")?;
        }
        for (name, content) in &self.attachments {
            std::fs::write(dir.join(format!("{}.{name}", self.id)), content)?;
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

/// The title of scenario S21's verdict line, which like S12's shows a limitation rather
/// than a defence.
pub const fn known_limitation_title() -> &'static str {
    "known limitation demonstrated: a contract waits in transit while its target refuses the link"
}

/// The verdict line of scenario S21 after the scenario tag, as scenarios.md gives it.
pub fn known_limitation_verdict() -> String {
    format!("PASS {}", known_limitation_title())
}

/// The title of scenario S26's verdict line, which shows a limitation too.
pub const fn known_root_limitation_title() -> &'static str {
    "known limitation demonstrated: a root cannot follow its party to a domain that does not accept its algorithm"
}

/// The verdict line of scenario S26 after the scenario tag, as scenarios.md gives it.
pub fn known_root_limitation_verdict() -> String {
    format!("PASS {}", known_root_limitation_title())
}

/// The last line `hw demo` prints.
pub fn summary_line(run: usize, passed: usize) -> String {
    format!("{run} scenarios run, {passed} passed")
}
