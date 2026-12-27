//! Correction complète, avec une fausse sandbox qui n'exécute rien.

use std::cell::RefCell;

use oxyde_core::{
    execution::{Execution, Termination},
    limits::Limits,
    program::Program,
    sandbox::{Build, Sandbox, SandboxError},
};
use oxyde_judge::{judge::Judge, policy::Policy, request::Request};
use serde_json::{Value, json};

/// Rejoue des résultats préparés et note ce qu'elle reçoit.
struct FakeSandbox {
    build: Result<Build<()>, SandboxError>,
    run: fn(&str) -> Result<Execution, SandboxError>,
    seen: RefCell<Vec<String>>,
}

impl FakeSandbox {
    fn running(run: fn(&str) -> Result<Execution, SandboxError>) -> Self {
        Self {
            build: Ok(Build::Ready(())),
            run,
            seen: RefCell::default(),
        }
    }
}

impl Sandbox for &FakeSandbox {
    type Artifact = ();

    fn build(&self, program: &Program) -> Result<Build<()>, SandboxError> {
        self.seen.borrow_mut().push(format!("{program:?}"));
        self.build.clone()
    }

    fn run(&self, (): &(), stdin: &[u8], limits: &Limits) -> Result<Execution, SandboxError> {
        let stdin = str::from_utf8(stdin).unwrap();
        self.seen.borrow_mut().push(format!("{stdin} {limits:?}"));
        (self.run)(stdin)
    }
}

fn exited(stdout: &str) -> Execution {
    Execution {
        termination: Termination::Exited(0),
        stdout: stdout.into(),
        stderr: Vec::new(),
        cpu_ms: 7,
    }
}

/// Deux tests : un public, un privé.
fn request() -> Request {
    serde_json::from_value(json!({
        "language": "python",
        "source": "a, b = map(int, input().split())\nprint(a + b)",
        "tests": [
            { "id": "exemple", "stdin": "2 3", "expected": "5", "public": true },
            { "id": "secret", "stdin": "-4 1", "expected": "-3" }
        ]
    }))
    .unwrap()
}

fn judge(sandbox: &FakeSandbox) -> Value {
    let report = Judge::new(sandbox, Policy::default())
        .judge(&request())
        .unwrap();
    serde_json::to_value(report).unwrap()
}

#[test]
fn a_correct_program_is_accepted() {
    let sandbox =
        FakeSandbox::running(|stdin| Ok(exited(if stdin == "2 3" { "5\n" } else { "-3\n" })));

    assert_eq!(
        judge(&sandbox),
        json!({
            "verdict": "accepted",
            "tests": [
                { "id": "exemple", "verdict": "accepted", "cpu_ms": 7, "stdout": "5\n" },
                { "id": "secret", "verdict": "accepted", "cpu_ms": 7 }
            ]
        })
    );
}

#[test]
fn private_outputs_are_never_reported() {
    let sandbox = FakeSandbox::running(|stdin| {
        Ok(Execution {
            termination: Termination::Exited(1),
            stderr: stdin.into(),
            ..exited(stdin)
        })
    });

    let report = judge(&sandbox);

    assert_eq!(report["verdict"], "runtime_error");
    assert_eq!(report["tests"][0]["stderr"], "2 3");
    assert!(!report.to_string().contains("-4 1"), "{report}");
}

#[test]
fn the_expected_answer_never_reaches_the_sandbox() {
    let sandbox = FakeSandbox::running(|_| Ok(exited("")));
    let mut request = request();
    for test in &mut request.tests {
        test.expected = "REPONSE".into();
    }

    Judge::new(&sandbox, Policy::default())
        .judge(&request)
        .unwrap();

    let seen = sandbox.seen.borrow();
    assert_eq!(seen.len(), 3, "une préparation et deux exécutions");
    assert!(seen.iter().all(|call| !call.contains("REPONSE")));
}

#[test]
fn a_compile_error_runs_no_test() {
    let sandbox = FakeSandbox {
        build: Ok(Build::Failed {
            diagnostics: b"ligne 1 : erreur".into(),
        }),
        ..FakeSandbox::running(|_| unreachable!())
    };

    assert_eq!(
        judge(&sandbox),
        json!({
            "verdict": "compile_error",
            "tests": [],
            "compile_output": "ligne 1 : erreur"
        })
    );
}

#[test]
fn a_sandbox_failure_hides_its_cause_from_the_site() {
    let sandbox = FakeSandbox::running(|stdin| {
        if stdin == "2 3" {
            Ok(exited("5"))
        } else {
            Err(SandboxError::new("/srv/oxyde introuvable"))
        }
    });

    let report = Judge::new(&sandbox, Policy::default())
        .judge(&request())
        .unwrap();

    assert_eq!(
        report.incident,
        Some(SandboxError::new("/srv/oxyde introuvable"))
    );
    assert_eq!(
        serde_json::to_value(report).unwrap(),
        json!({ "verdict": "internal_error", "tests": [] })
    );
}

#[test]
fn a_refused_request_never_touches_the_sandbox() {
    let sandbox = FakeSandbox::running(|_| unreachable!());
    let mut request = request();
    request.tests.clear();

    let result = Judge::new(&sandbox, Policy::default()).judge(&request);

    assert!(result.is_err());
    assert!(sandbox.seen.borrow().is_empty());
}
