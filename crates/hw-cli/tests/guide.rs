// SPDX-License-Identifier: Apache-2.0

//! The checks that apply to every page of `docs/guide/` that exists (SPEC 6.11), so that a
//! page is checked the moment it lands. Each check is a function over text, run on the
//! pages and on a fixture that must fail it.

use clap::CommandFactory;
use hw_cli::commands::Cli;
use hw_cli::demo::registered;
use hw_types::reject::Reject;
use std::path::{Path, PathBuf};

mod routes_reader;

/// The seventeen files of SPEC 6.11's table.
const PAGES: [&str; 17] = [
    "README.md",
    "01-problem.md",
    "02-actors.md",
    "03-cryptography.md",
    "04-identity-and-lanes.md",
    "05-submissions.md",
    "06-ordering-and-evidence.md",
    "07-contracts.md",
    "08-quantum-day.md",
    "09-adversary.md",
    "10-limitations.md",
    "11-running-and-operating.md",
    "12-code-map.md",
    "13-verification.md",
    "14-white-paper-map.md",
    "15-prior-art.md",
    "16-design-rationale.md",
];
const GLOSSARY: &str = "glossary.md";
const PAPER_MAP: &str = "14-white-paper-map.md";

/// The flows a sequence diagram must exist for (the guide page protocol).
const FLOWS: [&str; 15] = [
    "party-registration",
    "chain-delegation",
    "submission-end-to-end",
    "key-chain-three-submissions",
    "pipelining-drop-reanchor",
    "revocation-supersession",
    "evidence-offline",
    "multi-party-authorize",
    "treasury-propose-approve-execute",
    "quantum-day-cutover",
    "moving-the-date",
    "adversary-attacks",
    "ordering-race-forgery-first",
    "ordering-race-honest-first",
    "participant-restart-catch-up",
];

/// The lifeline names a sequence diagram may use, as `02-actors.md` lists them.
const DIAGRAM_NAMES: [&str; 13] = [
    "Party A",
    "Party B",
    "Party C",
    "Treasury party T",
    "Participant a",
    "Participant b",
    "Participant c",
    "Sequencer",
    "Governance member",
    "Treasury member",
    "Evidence verifier",
    "Adversary",
    "Operator",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Every page of the guide on disk: its file name and text.
fn pages() -> Vec<(String, String)> {
    let dir = root().join("docs/guide");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("docs/guide: {e}"))
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "md"))
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read_to_string(e.path()).unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Lines of `text` outside fenced code blocks, with their 1-based numbers.
fn prose_lines(text: &str) -> Vec<(usize, &str)> {
    let mut fenced = false;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push((i + 1, line));
        }
    }
    out
}

/// The fenced blocks of `text`: the info string and the lines.
fn fenced_blocks(text: &str) -> Vec<(String, Vec<String>)> {
    let mut blocks = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    for line in text.lines() {
        let t = line.trim_start();
        if let Some(info) = t.strip_prefix("```") {
            match current.take() {
                Some(b) => blocks.push(b),
                None => current = Some((info.trim().to_string(), Vec::new())),
            }
        } else if let Some((_, lines)) = current.as_mut() {
            lines.push(line.to_string());
        }
    }
    blocks
}

fn mermaid_blocks(text: &str) -> Vec<Vec<String>> {
    fenced_blocks(text)
        .into_iter()
        .filter(|(info, _)| info == "mermaid")
        .map(|(_, lines)| lines)
        .collect()
}

fn headings(text: &str) -> Vec<String> {
    prose_lines(text)
        .into_iter()
        .filter(|(_, l)| l.starts_with('#'))
        .map(|(_, l)| l.to_string())
        .collect()
}

// ---- the checks, each over one page's text --------------------------------------------

/// `Err` names the problem with the page's opening.
fn check_opening(text: &str) -> Result<(), String> {
    let prose = prose_lines(text);
    let h1: Vec<&(usize, &str)> = prose.iter().filter(|(_, l)| l.starts_with("# ")).collect();
    if h1.len() != 1 {
        return Err(format!("{} single-# headings, want one", h1.len()));
    }
    let mut lines = text.lines().skip_while(|l| l.trim().is_empty());
    if lines.next().is_none_or(|l| !l.starts_with("# ")) {
        return Err("the page does not start with its # heading".into());
    }
    let mut rest = lines.skip_while(|l| l.trim().is_empty());
    match rest.next() {
        Some(p)
            if !p.starts_with('#')
                && !p.starts_with("```")
                && !p.starts_with('|')
                && !p.starts_with("- ")
                && !p.starts_with("<!--") =>
        {
            Ok(())
        }
        other => Err(format!("no paragraph follows the heading: {other:?}")),
    }
}

fn check_headings_have_no_working_name(text: &str) -> Result<(), String> {
    for h in headings(text) {
        if h.to_lowercase().contains("headwater") {
            return Err(format!("heading names the working name: {h}"));
        }
    }
    Ok(())
}

/// A lifeline declaration: its id and the name it shows.
struct Lifeline {
    id: String,
    name: String,
}

const ARROWS: [&str; 10] = [
    "-->>", "->>", "--x", "-x", "--)", "-)", "-->", "->", "<<--", "<<-",
];

/// The two ends of a message line (`A->>B: text`), if it is one.
fn message_ends(line: &str) -> Option<(String, String, String)> {
    let line = line.trim();
    let (head, text) = line.split_once(':')?;
    for arrow in ARROWS {
        if let Some((from, to)) = head.split_once(arrow) {
            let to = to.trim_start_matches(['+', '-']).trim();
            return Some((
                from.trim().to_string(),
                to.to_string(),
                text.trim().to_string(),
            ));
        }
    }
    None
}

/// The lifelines a sequence diagram declares and every `(from, to, label)` of its messages.
fn sequence_parts(block: &[String]) -> (Vec<Lifeline>, Vec<(String, String, String)>) {
    let mut lifelines = Vec::new();
    let mut messages = Vec::new();
    for line in block.iter().skip(1) {
        let t = line.trim();
        let decl = t
            .strip_prefix("participant ")
            .or_else(|| t.strip_prefix("actor "));
        if let Some(rest) = decl {
            match rest.split_once(" as ") {
                Some((id, name)) => lifelines.push(Lifeline {
                    id: id.trim().to_string(),
                    name: name.trim().to_string(),
                }),
                None => lifelines.push(Lifeline {
                    id: rest.trim().to_string(),
                    name: rest.trim().to_string(),
                }),
            }
        } else if let Some(m) = message_ends(t) {
            messages.push(m);
        }
    }
    (lifelines, messages)
}

fn is_sequence(block: &[String]) -> bool {
    block
        .first()
        .is_some_and(|l| l.trim().starts_with("sequenceDiagram"))
}

fn check_lifelines(text: &str) -> Result<(), String> {
    for block in mermaid_blocks(text).iter().filter(|b| is_sequence(b)) {
        let (lifelines, messages) = sequence_parts(block);
        for l in &lifelines {
            if !DIAGRAM_NAMES.contains(&l.name.as_str()) {
                return Err(format!(
                    "lifeline {:?} is not a name of 02-actors.md",
                    l.name
                ));
            }
        }
        for (from, to, _) in &messages {
            for end in [from, to] {
                if !lifelines.iter().any(|l| &l.id == end) {
                    return Err(format!("message end {end:?} is not a declared lifeline"));
                }
            }
        }
    }
    Ok(())
}

const METHODS: [&str; 5] = ["GET", "POST", "PUT", "DELETE", "PATCH"];

/// Every `METHOD /path` in a string: the method, a space, then a path up to a space,
/// a backtick, a closing parenthesis, a comma or the end.
fn http_labels(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for method in METHODS {
        let needle = format!("{method} /");
        let mut from = 0;
        while let Some(at) = text[from..].find(&needle) {
            let start = from + at;
            let before_ok = text[..start]
                .chars()
                .next_back()
                .is_none_or(|c| !is_word_char(c));
            let path_start = start + method.len() + 1;
            let end = text[path_start..]
                .find(|c: char| c.is_whitespace() || "`),;<".contains(c))
                .map_or(text.len(), |e| path_start + e);
            if before_ok {
                out.push(format!(
                    "{method} {}",
                    text[path_start..end].trim_end_matches('.')
                ));
            }
            from = path_start;
        }
    }
    out
}

/// The `### METHOD path` headings of `docs/api.md`.
fn api_routes() -> Vec<String> {
    read("docs/api.md")
        .lines()
        .filter_map(|l| l.strip_prefix("### "))
        .map(|h| h.trim().to_string())
        .collect()
}

fn check_http_labels(text: &str, routes: &[String]) -> Result<(), String> {
    for block in mermaid_blocks(text).iter().filter(|b| is_sequence(b)) {
        let (_, messages) = sequence_parts(block);
        for (_, _, label) in messages {
            for l in http_labels(&label) {
                if !routes.contains(&l) {
                    return Err(format!("{l} is not a route heading of docs/api.md"));
                }
            }
        }
    }
    Ok(())
}

/// Tokens that start at a word boundary: `prefix` then characters of `class`.
fn tokens(text: &str, prefix: &str, class: impl Fn(char) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(prefix) {
        let start = from + at;
        let before_ok = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !(is_word_char(c) || c == '-' || c == '/' || c == '.'));
        let body_start = start + prefix.len();
        let end = text[body_start..]
            .find(|c: char| !class(c))
            .map_or(text.len(), |e| body_start + e);
        if before_ok {
            out.push(text[start..end].to_string());
        }
        from = body_start;
    }
    out
}

fn check_codes_and_tags(text: &str) -> Result<(), String> {
    for t in tokens(text, "E_", |c| c.is_ascii_uppercase() || c == '_') {
        let t = t.trim_end_matches('_');
        if Reject::from_code(t).is_none() {
            return Err(format!("{t} is not a rejection code"));
        }
    }
    for t in tokens(text, "hw/", |c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '/' || c == '-'
    }) {
        if t.ends_with("/v1") && !hw_types::tags::ALL.contains(&t.as_str()) {
            return Err(format!("{t} is not a domain-separation tag"));
        }
    }
    Ok(())
}

fn claim_ids() -> Vec<String> {
    read("docs/CLAIMS.md")
        .lines()
        .filter(|l| l.starts_with("| C-"))
        .map(|l| {
            l.trim_start_matches("| ")
                .split(' ')
                .next()
                .unwrap()
                .to_string()
        })
        .collect()
}

fn assertion_ids() -> Vec<&'static str> {
    registered()
        .iter()
        .flat_map(|s| s.assertions.iter().copied())
        .collect()
}

fn check_ids(text: &str, claims: &[String], assertions: &[&str]) -> Result<(), String> {
    for t in tokens(text, "S", |c| c.is_ascii_digit() || c == '-' || c == 'E') {
        let digits: String = t[1..].chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            continue;
        }
        let rest = &t[1 + digits.len()..];
        let n: u32 = digits.parse().unwrap();
        if !(1..=12).contains(&n) {
            return Err(format!("{t}: there is no scenario S{n}"));
        }
        if let Some(k) = rest.strip_prefix("-E") {
            if k.is_empty() || !k.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if !assertions.contains(&t.as_str()) {
                return Err(format!("{t} is not a registered assertion id"));
            }
        }
    }
    for t in tokens(text, "C-", |c| c.is_ascii_digit()) {
        if t.len() > 2 && !claims.contains(&t) {
            return Err(format!("{t} is not in docs/CLAIMS.md"));
        }
    }
    Ok(())
}

/// Every `<!-- flow: id -->` marker: its id.
fn flow_markers(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            l.strip_prefix("<!-- flow:")
                .and_then(|r| r.strip_suffix("-->"))
                .map(|id| id.trim().to_string())
        })
        .collect()
}

fn check_flow_markers(text: &str) -> Result<(), String> {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let l = line.trim();
        let Some(id) = l
            .strip_prefix("<!-- flow:")
            .and_then(|r| r.strip_suffix("-->"))
            .map(str::trim)
        else {
            continue;
        };
        if !FLOWS.contains(&id) {
            return Err(format!("flow marker {id:?} is not a known flow"));
        }
        let mut next = lines[i + 1..].iter().skip_while(|l| l.trim().is_empty());
        if next.next().is_none_or(|l| l.trim() != "```mermaid") {
            return Err(format!("flow {id}: no mermaid block follows the marker"));
        }
        let first = next.next().map(|l| l.trim());
        if first != Some("sequenceDiagram") {
            return Err(format!(
                "flow {id}: the block does not start with sequenceDiagram"
            ));
        }
    }
    Ok(())
}

fn check_paper_and_blog(name: &str, text: &str) -> Result<(), String> {
    let lower = text.to_lowercase();
    if name != PAPER_MAP && lower.contains("white paper") {
        return Err("mentions the white paper".into());
    }
    if lower.contains("blog") {
        return Err("mentions the blog".into());
    }
    Ok(())
}

// ---- the tests ---------------------------------------------------------------------------

fn each_page(check: impl Fn(&str, &str) -> Result<(), String>) {
    let pages = pages();
    assert!(!pages.is_empty(), "docs/guide holds no page");
    for (name, text) in &pages {
        if let Err(e) = check(name, text) {
            panic!("{name}: {e}");
        }
    }
}

#[test]
fn guide_has_pages_and_only_listed_file_names() {
    let pages = pages();
    assert!(!pages.is_empty(), "docs/guide holds no page");
    for (name, _) in &pages {
        assert!(
            PAGES.contains(&name.as_str()) || name == GLOSSARY,
            "{name} is not a file of SPEC 6.11's table"
        );
        assert!(!name.to_lowercase().contains("headwater"), "{name}");
    }
    assert!(pages.iter().any(|(n, _)| n == "02-actors.md"));
    assert!(pages.iter().any(|(n, _)| n == GLOSSARY));
}

#[test]
fn every_page_opens_with_a_heading_and_a_paragraph() {
    each_page(|_, t| check_opening(t));
    assert!(check_opening("no heading\n").is_err());
    assert!(check_opening("# One\n\n## Two\n").is_err());
    assert!(check_opening("# One\n\nText.\n\n# Another\n").is_err());
    assert!(check_opening("# One\n\nText.\n").is_ok());
}

#[test]
fn no_heading_uses_the_working_name() {
    each_page(|_, t| check_headings_have_no_working_name(t));
    assert!(check_headings_have_no_working_name("# The Headwater guide\n").is_err());
    assert!(check_headings_have_no_working_name("# Guide\n\nHeadwater is in prose.\n").is_ok());
}

fn diagram(lines: &[&str]) -> String {
    format!("```mermaid\n{}\n```\n", lines.join("\n"))
}

#[test]
fn sequence_diagram_lifelines_are_defined_actors() {
    each_page(|_, t| check_lifelines(t));
    let good = diagram(&[
        "sequenceDiagram",
        "  participant P as Participant a",
        "  participant S as Sequencer",
        "  P->>S: hello",
    ]);
    assert!(check_lifelines(&good).is_ok());
    let alias_form = diagram(&[
        "sequenceDiagram",
        "  actor X as Operator",
        "  participant Sequencer",
    ]);
    assert!(check_lifelines(&alias_form).is_ok());
    let unknown = diagram(&["sequenceDiagram", "  participant B as The Bank"]);
    assert!(check_lifelines(&unknown).is_err());
    let undeclared = diagram(&[
        "sequenceDiagram",
        "  participant S as Sequencer",
        "  S->>Z: hi",
    ]);
    assert!(check_lifelines(&undeclared).is_err());
}

#[test]
fn http_labels_in_diagrams_are_documented_routes() {
    let routes = api_routes();
    assert!(routes.len() >= 20);
    each_page(|_, t| check_http_labels(t, &routes));
    let ok = diagram(&[
        "sequenceDiagram",
        "  participant P as Participant a",
        "  participant S as Sequencer",
        "  P->>S: POST /v1/submit",
    ]);
    assert!(check_http_labels(&ok, &routes).is_ok());
    let bad = ok.replace("/v1/submit", "/v1/send");
    assert!(check_http_labels(&bad, &routes).is_err());
}

#[test]
fn rejection_codes_and_tags_in_the_guide_exist() {
    each_page(|_, t| check_codes_and_tags(t));
    assert!(check_codes_and_tags("`E_COMMITMENT_MISMATCH` and `hw/commit/v1`").is_ok());
    assert!(check_codes_and_tags("`E_NO_SUCH_CODE`").is_err());
    assert!(check_codes_and_tags("`hw/nothing/v1`").is_err());
    // A path that merely contains `hw/` is not a tag.
    assert!(check_codes_and_tags("crates/hw/x/v1 and `hw-types`").is_ok());
}

#[test]
fn scenario_claim_and_assertion_ids_in_the_guide_exist() {
    let claims = claim_ids();
    let assertions = assertion_ids();
    assert!(!claims.is_empty() && !assertions.is_empty());
    each_page(|_, t| check_ids(t, &claims, &assertions));
    assert!(check_ids("S1, S12, S8-E4 and C-01", &claims, &assertions).is_ok());
    assert!(check_ids("S13", &claims, &assertions).is_err());
    assert!(check_ids("S0", &claims, &assertions).is_err());
    assert!(check_ids("S8-E99", &claims, &assertions).is_err());
    assert!(check_ids("C-99", &claims, &assertions).is_err());
    // Words that merely start with S, and the placeholder, are not ids.
    assert!(check_ids("SHA2-128s, SLH-DSA, `C-nn`, S-box", &claims, &assertions).is_ok());
}

#[test]
fn flow_markers_are_known_and_precede_a_sequence_diagram() {
    each_page(|_, t| check_flow_markers(t));
    let ok = format!(
        "<!-- flow: party-registration -->\n\n{}",
        diagram(&["sequenceDiagram", "  participant S as Sequencer"])
    );
    assert!(check_flow_markers(&ok).is_ok());
    assert_eq!(flow_markers(&ok), ["party-registration"]);
    assert!(check_flow_markers(&ok.replace("party-registration", "made-up")).is_err());
    assert!(check_flow_markers(&ok.replace("sequenceDiagram", "flowchart LR")).is_err());
    assert!(check_flow_markers("<!-- flow: party-registration -->\n\nText only.\n").is_err());
    assert_eq!(FLOWS.len(), 15);
}

#[test]
fn only_the_paper_map_discusses_the_paper() {
    each_page(check_paper_and_blog);
    assert!(check_paper_and_blog("05-submissions.md", "see the white paper").is_err());
    assert!(check_paper_and_blog(PAPER_MAP, "the white paper is not written").is_ok());
    assert!(check_paper_and_blog(PAPER_MAP, "the blog series").is_err());
}

/// The first column of the `## Names used in diagrams` table, backticks removed.
fn diagram_name_table(text: &str) -> Vec<String> {
    let after = text
        .split("\n## Names used in diagrams\n")
        .nth(1)
        .expect("a `## Names used in diagrams` section");
    let section = after.split("\n## ").next().unwrap();
    section
        .lines()
        .filter(|l| l.starts_with('|'))
        .filter_map(|l| l.trim().trim_matches('|').split('|').next())
        .map(|c| c.trim().trim_matches('`').to_string())
        .filter(|c| c != "Name" && !c.starts_with("---") && !c.is_empty())
        .collect()
}

#[test]
fn actors_page_defines_every_diagram_name() {
    let text = read("docs/guide/02-actors.md");
    let names = diagram_name_table(&text);
    assert_eq!(
        names, DIAGRAM_NAMES,
        "the table is exactly the allowed names, in order"
    );
    // The page has a flowchart and every actor of the task has a paragraph and a row.
    assert!(
        mermaid_blocks(&text)
            .iter()
            .any(|b| b[0].trim().starts_with("flowchart"))
    );
    for actor in [
        "party",
        "participant",
        "ordering service",
        "governance member",
        "treasury member",
        "evidence verifier",
        "simulated adversary",
    ] {
        assert!(
            text.contains(&format!("**{actor}**")),
            "{actor} is not introduced"
        );
        assert!(text.to_lowercase().contains(actor), "{actor}");
    }
    // The trust table has one row per actor, each naming a scenario.
    let trust = text
        .split("## Trust table")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    let rows: Vec<&str> = trust
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Actor") && !l.starts_with("| ---"))
        .collect();
    assert_eq!(rows.len(), 7, "{rows:?}");
    for row in rows {
        assert!(row.contains(" S"), "no scenario in {row}");
    }
}

// ---- links, anchors, the index and the glossary (SPEC 6.11, first, seventh, eighth checks) ----

/// GitHub's anchor for each heading of `text`, repeats numbered `-1`, `-2`.
fn anchors(text: &str) -> Vec<String> {
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut out = Vec::new();
    for (_, line) in prose_lines(text) {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if hashes == 0 || hashes > 6 || !line[hashes..].starts_with(' ') {
            continue;
        }
        let mut title = line[hashes..].trim().to_string();
        // `[text](target)` keeps only its text.
        while let Some(at) = title.find("](") {
            let Some(end) = title[at..].find(')') else {
                break;
            };
            title.replace_range(at..at + end + 1, "");
        }
        let slug: String = title
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || *c == ' ')
            .map(|c| if c == ' ' { '-' } else { c })
            .collect();
        let n = seen.entry(slug.clone()).or_insert(0);
        out.push(if *n == 0 {
            slug.clone()
        } else {
            format!("{slug}-{n}")
        });
        *n += 1;
    }
    out
}

/// The targets of `[text](target)` links in prose, outside code spans and fenced blocks.
fn link_targets(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (_, line) in prose_lines(text) {
        let mut plain = String::new();
        for (i, part) in line.split('`').enumerate() {
            if i % 2 == 0 {
                plain.push_str(part);
            } else {
                plain.push(' ');
            }
        }
        let mut from = 0;
        while let Some(at) = plain[from..].find("](") {
            let start = from + at + 2;
            let Some(end) = plain[start..].find(')') else {
                break;
            };
            out.push(plain[start..start + end].trim().to_string());
            from = start + end;
        }
    }
    out
}

/// What is wrong with the links of the page `rel` (a path from the repository root).
fn check_links(rel: &str, text: &str) -> Result<(), String> {
    let dir = Path::new(rel).parent().unwrap_or(Path::new(""));
    for target in link_targets(text) {
        if target.is_empty()
            || target.starts_with("http://")
            || target.starts_with("https://")
            || target.starts_with("mailto:")
        {
            continue;
        }
        let (file, anchor) = match target.split_once('#') {
            Some((f, a)) => (f, Some(a)),
            None => (target.as_str(), None),
        };
        let path = if file.is_empty() {
            PathBuf::from(rel)
        } else {
            dir.join(file)
        };
        let full = root().join(&path);
        if !full.exists() {
            return Err(format!("{target}: {} does not exist", path.display()));
        }
        if let Some(a) = anchor
            && full.extension().is_some_and(|x| x == "md")
        {
            let body = std::fs::read_to_string(&full).unwrap();
            if !anchors(&body).iter().any(|h| h == a) {
                return Err(format!("{target}: no heading with that anchor"));
            }
        }
    }
    Ok(())
}

#[test]
fn every_listed_page_exists() {
    for name in PAGES.iter().chain([&GLOSSARY]) {
        let path = root().join("docs/guide").join(name);
        assert!(path.is_file(), "docs/guide/{name} is missing");
    }
    assert_eq!(PAGES.len(), 17);
}

#[test]
fn relative_links_and_anchors_resolve() {
    let mut files: Vec<String> = pages()
        .into_iter()
        .map(|(n, _)| format!("docs/guide/{n}"))
        .collect();
    files.extend(["README.md", "docs/CLAIMS.md", "docs/api.md"].map(String::from));
    for rel in &files {
        if let Err(e) = check_links(rel, &read(rel)) {
            panic!("{rel}: {e}");
        }
    }
    // The anchor rule is GitHub's.
    assert_eq!(
        anchors("# A `b` (c)\n\n## Same\n\n## Same\n\n```\n# not a heading\n```\n"),
        ["a-b-c", "same", "same-1"]
    );
    // The check fails on a missing file and on a missing heading.
    assert!(check_links("docs/guide/x.md", "[a](no-such-file.md)").is_err());
    assert!(check_links("docs/guide/x.md", "[a](01-problem.md#no-such-heading)").is_err());
    assert!(check_links("docs/guide/x.md", "[a](glossary.md#attestation)").is_ok());
    assert!(check_links("docs/guide/x.md", "`[a](no-such-file.md)`").is_ok());
}

/// The `### ` entries of the glossary.
fn glossary_terms() -> Vec<String> {
    read("docs/guide/glossary.md")
        .lines()
        .filter_map(|l| l.strip_prefix("### "))
        .map(|t| t.trim().to_string())
        .collect()
}

/// The bold spans of a page's prose that are terms: run-in headings ending in a full stop
/// are labels, not terms.
fn bold_terms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (_, line) in prose_lines(text) {
        let mut parts = line.split("**");
        parts.next();
        while let Some(span) = parts.next() {
            let term = span.trim();
            if !term.is_empty() && !term.ends_with('.') {
                out.push(term.to_string());
            }
            if parts.next().is_none() {
                break;
            }
        }
    }
    out
}

fn in_glossary(term: &str, glossary: &[String]) -> bool {
    let t = term.to_lowercase();
    glossary.iter().any(|g| {
        let g = g.to_lowercase();
        g == t || format!("{g}s") == t || g == t.trim_end_matches('s')
    })
}

#[test]
fn every_glossary_term_is_used() {
    let terms = glossary_terms();
    assert!(terms.len() > 20);
    let others: String = pages()
        .into_iter()
        .filter(|(n, _)| n != GLOSSARY)
        .map(|(_, t)| t.to_lowercase())
        .collect::<Vec<_>>()
        .join("\n");
    for term in &terms {
        assert!(
            others.contains(&term.to_lowercase()),
            "glossary term {term:?} is used in no other page"
        );
    }
}

#[test]
fn every_bold_term_is_in_the_glossary() {
    let glossary = glossary_terms();
    for (name, text) in pages().iter().filter(|(n, _)| n != GLOSSARY) {
        for term in bold_terms(text) {
            assert!(
                in_glossary(&term, &glossary),
                "{name}: bold term {term:?} has no glossary entry"
            );
        }
    }
    assert_eq!(bold_terms("a **term** and **Label.** here"), ["term"]);
    assert!(!in_glossary("unlisted", &["listed".to_string()]));
    assert!(in_glossary("Choices", &["choice".to_string()]));
}

#[test]
fn guide_index_links_to_every_page() {
    let index = read("docs/guide/README.md");
    for name in PAGES.iter().skip(1).chain([&GLOSSARY]) {
        assert!(
            link_targets(&index)
                .iter()
                .any(|t| t.split('#').next() == Some(name)),
            "docs/guide/README.md does not link to {name}"
        );
    }
    assert!(!index.to_lowercase().contains("blog"));
}

// ---- coverage of the protocol and of the code's vocabulary (SPEC 6.11, second and third) ----

fn all_guide_text() -> String {
    pages()
        .into_iter()
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The numbers of the numbered `## ` and `### ` headings of `docs/protocol.md`.
fn protocol_numbers() -> Vec<String> {
    read("docs/protocol.md")
        .lines()
        .filter_map(|l| l.strip_prefix("### ").or_else(|| l.strip_prefix("## ")))
        .filter_map(|h| h.split_whitespace().next())
        .map(|n| n.trim_end_matches('.').to_string())
        .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .collect()
}

/// Every `PROTO §n` of a text: the number.
fn proto_citations(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    let needle = "PROTO §";
    while let Some(at) = text[from..].find(needle) {
        let start = from + at + needle.len();
        let end = text[start..]
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .map_or(text.len(), |e| start + e);
        let n = text[start..end].trim_end_matches('.');
        if !n.is_empty() {
            out.push(n.to_string());
        }
        from = start;
    }
    out
}

/// The protocol headings no guide page explains yet: PROTO §14 to §16. The guide tasks
/// remove them from this list as their pages land.
const PENDING_GUIDE_SECTIONS: &[&str] = &[
    "14", "14.1", "14.2", "14.3", "15", "15.1", "15.2", "15.3", "15.4", "15.5", "16",
];

#[test]
fn pending_guide_sections_are_still_uncited() {
    let numbers = protocol_numbers();
    let cited = proto_citations(&all_guide_text());
    let rows = code_map_rows();
    for n in PENDING_GUIDE_SECTIONS {
        assert!(
            numbers.iter().any(|x| x == n),
            "{n} is not a protocol heading"
        );
        assert!(
            !cited.iter().any(|x| x == n),
            "PROTO §{n} is cited: remove it from PENDING_GUIDE_SECTIONS"
        );
        assert!(
            !rows
                .iter()
                .any(|r| r[0].split_whitespace().next() == Some(n)),
            "PROTO §{n} has a code-map row: remove it from PENDING_GUIDE_SECTIONS"
        );
    }
}

#[test]
fn every_protocol_heading_is_cited() {
    let numbers = protocol_numbers();
    assert!(numbers.len() >= 20, "{numbers:?}");
    let cited = proto_citations(&all_guide_text());
    for n in numbers
        .iter()
        .filter(|n| !PENDING_GUIDE_SECTIONS.contains(&n.as_str()))
    {
        assert!(cited.contains(n), "no guide page cites `PROTO §{n}`");
    }
    assert_eq!(
        proto_citations("`PROTO §6.1`, PROTO §4. And PROTO §"),
        ["6.1", "4"]
    );
}

#[test]
fn every_rejection_code_algorithm_and_tag_is_in_the_guide() {
    let text = all_guide_text();
    for r in Reject::ALL {
        assert!(
            text.contains(r.as_str()),
            "{} is not in the guide",
            r.as_str()
        );
    }
    for a in hw_types::alg::AlgId::ALL {
        assert!(
            text.contains(a.name()),
            "algorithm {} is not in the guide",
            a.name()
        );
    }
    for t in hw_types::tags::ALL {
        assert!(text.contains(t), "tag {t} is not in the guide");
    }
}

/// The rows of the `## Configuration` table of `11-running-and-operating.md`: key, default.
fn config_rows(text: &str) -> Vec<(String, String)> {
    let section = text
        .split("\n## Configuration\n")
        .nth(1)
        .expect("a `## Configuration` section")
        .split("\n## ")
        .next()
        .unwrap();
    section
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| {
            let cells: Vec<&str> = l.trim().trim_matches('|').split('|').collect();
            (
                cells[0].trim().trim_matches('`').to_string(),
                cells[1].trim().trim_matches('`').to_string(),
            )
        })
        .collect()
}

#[test]
fn config_table_matches_config_keys_and_defaults() {
    let rows = config_rows(&read("docs/guide/11-running-and-operating.md"));
    let defaults = hw_types::config::Config::default();
    let keys: Vec<String> = rows.iter().map(|(k, _)| k.clone()).collect();
    let want: Vec<String> = hw_types::config::Config::KEYS
        .iter()
        .map(|k| k.to_string())
        .collect();
    assert_eq!(keys, want, "the table has exactly Config::KEYS, in order");
    for (key, shown) in &rows {
        assert_eq!(
            Some(shown.clone()),
            defaults.get(key),
            "the default of {key} in the table"
        );
    }
}

/// Every backticked span of the prose of a text.
fn code_spans(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (_, line) in prose_lines(text) {
        for (i, part) in line.split('`').enumerate() {
            if i % 2 == 1 {
                out.push(part.to_string());
            }
        }
    }
    out
}

/// A span that is exactly `METHOD /path`.
fn route_span(span: &str) -> Option<String> {
    let (m, path) = span.split_once(' ')?;
    (METHODS.contains(&m) && path.starts_with('/') && !path.contains(' ')).then(|| span.to_string())
}

fn real_routes() -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for (_, file) in routes_reader::SERVICES {
        out.extend(routes_reader::routes_of(&read(file)));
    }
    // The tap declares no routes: it forwards every path (`docs/api.md`).
    out.insert("GET /{path}".to_string());
    out.insert("POST /{path}".to_string());
    out
}

#[test]
fn routes_in_the_guide_match_the_routers() {
    let real = real_routes();
    assert!(real.len() >= 20);
    let in_guide: std::collections::BTreeSet<String> = code_spans(&all_guide_text())
        .iter()
        .filter_map(|s| route_span(s))
        .collect();
    for r in &real {
        assert!(in_guide.contains(r), "route {r} is not in the guide");
    }
    for g in &in_guide {
        assert!(
            real.contains(g),
            "the guide names {g}, which is not a route"
        );
    }
    assert_eq!(route_span("GET /v1/health"), Some("GET /v1/health".into()));
    assert_eq!(route_span("GET the thing"), None);
}

/// Every subcommand path of the CLI, as space-joined words below `hw`, groups included.
fn cli_paths() -> std::collections::BTreeSet<String> {
    fn walk(cmd: &clap::Command, prefix: &str, out: &mut std::collections::BTreeSet<String>) {
        for sub in cmd.get_subcommands() {
            if sub.get_name() == "help" {
                continue;
            }
            let path = format!("{prefix} {}", sub.get_name());
            out.insert(path.clone());
            walk(sub, &path, out);
        }
    }
    let mut out = std::collections::BTreeSet::new();
    walk(&Cli::command(), "hw", &mut out);
    out
}

/// The subcommand paths a span names (`hw party create --label x` names `hw party` and
/// `hw party create`), or an error for a word that is not a subcommand of a command that
/// has subcommands. Words after a leaf command are its arguments.
fn span_paths(span: &str) -> Result<Vec<String>, String> {
    let mut words = span.split_whitespace();
    if words.next() != Some("hw") {
        return Ok(Vec::new());
    }
    let mut cmd = Cli::command();
    let mut path = "hw".to_string();
    let mut out = Vec::new();
    for w in words {
        if w.starts_with('-') || w.starts_with('<') {
            break;
        }
        let Some(sub) = cmd.get_subcommands().find(|c| c.get_name() == w).cloned() else {
            if cmd.has_subcommands() {
                return Err(format!("`{span}`: {w:?} is not a subcommand of `{path}`"));
            }
            break;
        };
        path = format!("{path} {w}");
        out.push(path.clone());
        cmd = sub;
    }
    Ok(out)
}

#[test]
fn hw_subcommands_in_the_guide_match_the_cli() {
    let real = cli_paths();
    assert!(real.len() >= 20, "{real:?}");
    let mut named = std::collections::BTreeSet::new();
    for span in code_spans(&all_guide_text()) {
        match span_paths(&span) {
            Ok(paths) => named.extend(paths),
            Err(e) => panic!("{e}"),
        }
    }
    for p in &real {
        assert!(named.contains(p), "`{p}` is not named in the guide");
    }
    assert!(span_paths("hw party create --label x").unwrap().len() == 2);
    assert!(span_paths("hw party creat").is_err());
    assert!(span_paths("hw-bench run").unwrap().is_empty());
}

// ---- facts the guide shares with the code (SPEC 6.11, fourth to sixth, code map) -----------

/// The rows of the markdown table that follows `heading` (up to the next heading): the cells,
/// without the separator row and the header row.
fn table_after(text: &str, heading: &str) -> Vec<Vec<String>> {
    let after = text
        .split(&format!("\n{heading}\n"))
        .nth(1)
        .unwrap_or_else(|| panic!("no heading {heading:?}"));
    let section = after.split("\n#").next().unwrap();
    section
        .lines()
        .filter(|l| l.starts_with('|'))
        .map(|l| {
            l.trim()
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().trim_matches('`').to_string())
                .collect::<Vec<String>>()
        })
        .skip(2)
        .collect()
}

/// The `key = value` lines of the ```example <name>``` block of a page.
fn example_block(text: &str, name: &str) -> std::collections::BTreeMap<String, String> {
    let info = format!("example {name}");
    fenced_blocks(text)
        .into_iter()
        .find(|(i, _)| *i == info)
        .unwrap_or_else(|| panic!("no ```{info} block"))
        .1
        .iter()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

#[test]
fn cryptography_sizes_match_hw_crypto() {
    use hw_crypto::registry::{lane_scheme, root_scheme, seal};
    use hw_types::alg::AlgId;
    let rows = table_after(&read("docs/guide/03-cryptography.md"), "### Sizes");
    assert_eq!(rows.len(), 7, "{rows:?}");
    for row in &rows {
        let (name, pk, sig): (&str, usize, usize) =
            (&row[0], row[1].parse().unwrap(), row[2].parse().unwrap());
        let (want_pk, want_sig) = match name {
            "x25519+ml-kem-768" => {
                let sl = seal();
                let keys = sl.keygen(&[5u8; 96]);
                let sealed = sl
                    .seal(
                        &keys.x25519_pk,
                        &keys.mlkem_pk,
                        b"sizes",
                        &[3u8; 32],
                        &[4u8; 32],
                        &[1u8; 12],
                    )
                    .unwrap();
                (keys.mlkem_pk.len(), sealed.mlkem_ct.len())
            }
            "fn-dsa-512" => {
                let f = hw_crypto::falcon::Falcon512;
                (f.pk_len(), f.sig_len())
            }
            other => {
                let alg = AlgId::ALL
                    .into_iter()
                    .find(|a| a.name() == other)
                    .unwrap_or_else(|| panic!("{other} is not an algorithm"));
                match root_scheme(alg) {
                    Some(s) => (s.pk_len(), s.sig_len()),
                    None => {
                        let s = lane_scheme(alg).unwrap();
                        (s.pk_len(), s.sig_len())
                    }
                }
            }
        };
        assert_eq!((pk, sig), (want_pk, want_sig), "{name}");
    }
}

#[test]
fn canon_worked_example_is_reproduced() {
    use hw_types::canon::Writer;
    use hw_types::records::Scope;
    let block = example_block(&read("docs/guide/03-cryptography.md"), "canon");
    let scope = Scope {
        templates: block["templates"]
            .split(',')
            .map(|t| t.trim().to_string())
            .collect(),
        max_amount: Some(block["max_amount"].parse().unwrap()),
    };
    let mut w = Writer::new();
    w.put(&scope);
    let bytes = w.finish();
    assert_eq!(hw_types::hexfmt::encode(&bytes), block["canonical"]);
}

#[test]
fn key_chain_worked_example_is_reproduced() {
    use hw_crypto::lane_key::derive_lane_key;
    use hw_crypto::registry::lane_scheme;
    use hw_types::alg::AlgId;
    let block = example_block(&read("docs/guide/03-cryptography.md"), "key-chain");
    let alg = AlgId::ALL
        .into_iter()
        .find(|a| a.name() == block["alg"])
        .expect("the example names an algorithm");
    let seed: [u8; 32] = hw_types::hexfmt::decode(&block["seed"])
        .unwrap()
        .try_into()
        .expect("a 32-byte seed");
    let scheme = lane_scheme(alg).unwrap();
    for i in 1..=3u64 {
        let pk = derive_lane_key(scheme, &seed, i).pk;
        assert_eq!(
            hw_types::hexfmt::encode(&pk),
            block[&format!("pk_{i}")],
            "pk_{i}"
        );
        let c = hw_ledger::build::commitment_at(alg, &seed, i);
        assert_eq!(
            hw_types::hexfmt::encode(&c),
            block[&format!("c_{i}")],
            "c_{i}"
        );
    }
}

/// Every function name defined with `fn` in a `.rs` file under `dir`.
fn fns_under(dir: &Path, out: &mut std::collections::BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            fns_under(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.extend(fn_names(&std::fs::read_to_string(&path).unwrap()));
        }
    }
}

fn fn_names(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in source.lines() {
        let t = line.trim_start();
        let Some(at) = t.find("fn ") else { continue };
        if !t[..at]
            .split_whitespace()
            .all(|w| matches!(w, "pub" | "async" | "const") || w.starts_with("pub("))
        {
            continue;
        }
        let name: String = t[at + 3..]
            .chars()
            .take_while(|c| is_word_char(*c))
            .collect();
        if !name.is_empty() {
            out.push(name);
        }
    }
    out
}

/// The `### Rule n` sections of `05-submissions.md`: the number and the text.
fn rule_sections(text: &str) -> Vec<(u32, String)> {
    let mut out: Vec<(u32, String)> = Vec::new();
    for (_, line) in prose_lines(text) {
        if let Some(n) = line.strip_prefix("### Rule ") {
            out.push((n.trim().parse().unwrap(), String::new()));
        } else if line.starts_with('#') {
            out.push((0, String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
            last.1.push('\n');
        }
    }
    out.retain(|(n, _)| *n != 0);
    out
}

/// The test named on the section's `Test: ` line.
fn named_test(section: &str) -> Option<String> {
    section
        .lines()
        .find_map(|l| l.strip_prefix("Test: "))
        .map(|t| t.trim().trim_matches('`').to_string())
}

#[test]
fn every_submission_rule_has_an_entry_naming_a_real_test() {
    let rules = rule_sections(&read("docs/guide/05-submissions.md"));
    let numbers: Vec<u32> = rules.iter().map(|(n, _)| *n).collect();
    assert_eq!(numbers, (1..=12).collect::<Vec<u32>>());
    let mut tests = std::collections::BTreeSet::new();
    fns_under(&root().join("crates/hw-ledger/tests"), &mut tests);
    for (n, body) in &rules {
        let name = named_test(body).unwrap_or_else(|| panic!("Rule {n} has no `Test: ` line"));
        assert!(
            tests.contains(&name),
            "Rule {n} names {name}, which is no test"
        );
    }
    assert_eq!(named_test("text\nTest: `a_b`\n"), Some("a_b".into()));
    assert_eq!(named_test("no test"), None);
    assert_eq!(
        fn_names("    pub fn a_b() {}\n// fn c\nlet x = fn_d;"),
        ["a_b"]
    );
}

fn code_map_rows() -> Vec<Vec<String>> {
    table_after(
        &read("docs/guide/12-code-map.md"),
        "## Where each protocol section is implemented",
    )
}

#[test]
fn code_map_names_a_real_file_and_function_for_every_protocol_heading() {
    let rows = code_map_rows();
    for n in protocol_numbers()
        .into_iter()
        .filter(|n| !PENDING_GUIDE_SECTIONS.contains(&n.as_str()))
    {
        assert!(
            rows.iter()
                .any(|r| r[0].split_whitespace().next() == Some(n.as_str())),
            "the code map has no row for PROTO section {n}"
        );
    }
    for row in &rows {
        let file = root().join(&row[1]);
        assert!(file.is_file(), "{}: no such file", row[1]);
        let names = fn_names(&std::fs::read_to_string(&file).unwrap());
        assert!(
            names.contains(&row[2]),
            "{}: no `fn {}` in it",
            row[1],
            row[2]
        );
    }
}

#[test]
fn every_required_flow_has_one_sequence_diagram() {
    let mut seen: Vec<String> = Vec::new();
    for (_, text) in pages() {
        seen.extend(flow_markers(&text));
    }
    for flow in FLOWS {
        let count = seen.iter().filter(|f| *f == flow).count();
        assert_eq!(count, 1, "flow {flow} has {count} markers, want one");
    }
    assert_eq!(seen.len(), FLOWS.len(), "a marker names no required flow");
    each_page(|_, t| check_flow_markers(t));
}

#[test]
fn the_other_required_diagram_kinds_are_present() {
    let first_lines = |page: &str| -> Vec<String> {
        mermaid_blocks(&read(&format!("docs/guide/{page}")))
            .iter()
            .map(|b| b[0].trim().to_string())
            .collect()
    };
    let has = |page: &str, kind: &str| first_lines(page).iter().any(|l| l.starts_with(kind));
    assert!(
        has("05-submissions.md", "flowchart"),
        "rule order flowchart"
    );
    assert!(
        has("04-identity-and-lanes.md", "stateDiagram"),
        "lane state diagram"
    );
    assert!(has("12-code-map.md", "flowchart"), "crate graph");
    assert!(
        has("11-running-and-operating.md", "flowchart"),
        "compose topology"
    );
}
