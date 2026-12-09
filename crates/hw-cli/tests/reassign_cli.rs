// SPDX-License-Identifier: Apache-2.0

//! The exit contract of `hw reassign` and `hw reclaim` (SPEC 6.2), against a stub
//! participant on loopback that answers each case.

use serde_json::{Value, json};
use std::process::{Command, Output};

/// What the stub answers to the POST, and what its journal says afterwards.
struct Case {
    posted: Value,
    later: Value,
}

fn entry(state: &str, code: Option<&str>) -> Value {
    json!({
        "local_id": 1,
        "reassignment_id": if state == "Started" || state == "Failed" {
            Value::Null
        } else {
            json!("ab".repeat(32))
        },
        "contract_id": "11".repeat(32),
        "from": "coop",
        "to": "main",
        "party": "22".repeat(32),
        "state": state,
        "code": code,
        "states": ["Started"],
    })
}

async fn stub(case: Case) -> String {
    use axum::routing::{get, post};
    let posted = case.posted.to_string();
    let answer = move || {
        let posted = posted.clone();
        async move { posted }
    };
    let later = json!({ "outbound": [], "inbound": [], "journal": [case.later] }).to_string();
    let app = axum::Router::new()
        .route("/v1/reassign", post(answer.clone()))
        .route("/v1/reclaim", post(answer))
        .route(
            "/v1/reassignments",
            get(move || {
                let later = later.clone();
                async move { later }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

/// The `hw` binary, with a wait short enough for a test.
async fn hw(args: Vec<String>) -> Output {
    tokio::task::spawn_blocking(move || {
        Command::new(env!("CARGO_BIN_EXE_hw"))
            .args(args)
            .env_clear()
            .env("HW_REASSIGN_WAIT_MS", "200")
            .env("HW_BATCH_INTERVAL_MS", "20")
            .output()
            .unwrap()
    })
    .await
    .unwrap()
}

async fn reassign(case: Case) -> (i32, String) {
    let url = stub(case).await;
    let args = [
        "reassign",
        "--participant",
        &url,
        "--contract",
        &"11".repeat(32),
        "--from",
        "coop",
        "--to",
        "main",
        "--party",
        &"22".repeat(32),
    ];
    let out = hw(args.iter().map(|a| a.to_string()).collect()).await;
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn reassign_exits_0_when_the_assign_is_accepted() {
    let (code, out) = reassign(Case {
        posted: entry("Unassigned", None),
        later: entry("Assigned", None),
    })
    .await;
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out,
        format!("assigned reassignment={}: Accepted\n", "ab".repeat(32))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn reassign_exits_3_and_prints_the_id_when_the_assign_is_pending() {
    let (code, out) = reassign(Case {
        posted: entry("Unassigned", None),
        later: entry("Unassigned", None),
    })
    .await;
    assert_eq!(code, 3, "{out}");
    assert_eq!(
        out,
        format!("in transit reassignment={}: pending\n", "ab".repeat(32))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn reassign_exits_3_and_prints_the_code_when_the_assign_is_rejected() {
    for (state, rejection) in [
        ("Unassigned", "E_UNKNOWN_PARTY"),
        ("Refused", "E_QUANTUM_DAY"),
    ] {
        let (code, out) = reassign(Case {
            posted: entry("Unassigned", None),
            later: entry(state, Some(rejection)),
        })
        .await;
        assert_eq!(code, 3, "{out}");
        assert_eq!(
            out,
            format!("in transit reassignment={}: {rejection}\n", "ab".repeat(32))
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn reassign_exits_1_when_the_unassign_is_rejected() {
    let (code, out) = reassign(Case {
        posted: entry("Failed", Some("E_UNKNOWN_DOMAIN")),
        later: entry("Failed", Some("E_UNKNOWN_DOMAIN")),
    })
    .await;
    assert_eq!(code, 1, "{out}");
    assert_eq!(out, "not moved: state=Failed E_UNKNOWN_DOMAIN\n");
    // An unassign that is still unsequenced when the wait ends has not succeeded either.
    let (code, out) = reassign(Case {
        posted: entry("Started", None),
        later: entry("Started", None),
    })
    .await;
    assert_eq!(code, 1, "{out}");
    assert_eq!(out, "not moved: state=Started pending\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn reclaim_prints_the_outcome() {
    for (state, rejection, printed, status) in [
        ("Reclaimed", None, "Accepted", 0),
        (
            "Refused",
            Some("E_CONTRACT_NOT_ACTIVE"),
            "E_CONTRACT_NOT_ACTIVE",
            1,
        ),
        ("Refused", Some("E_QUANTUM_DAY"), "pending", 1),
    ] {
        let url = stub(Case {
            posted: entry(state, rejection),
            later: entry(state, rejection),
        })
        .await;
        let id = "ab".repeat(32);
        let args = [
            "reclaim",
            "--participant",
            &url,
            "--reassignment",
            &id,
            "--party",
            &"22".repeat(32),
        ];
        let out = hw(args.iter().map(|a| a.to_string()).collect()).await;
        assert_eq!(out.status.code(), Some(status), "{state}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("reclaim reassignment={id}: {printed}\n")
        );
    }
}
