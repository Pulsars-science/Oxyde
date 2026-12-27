//! Exécutions dans de vraies machines.
//!
//! Ces tests demandent KVM et les fichiers produits par `images/build.sh` :
//! `cargo test -p oxyde-firecracker -- --ignored`

use std::path::Path;

use oxyde_core::{
    execution::{Execution, Termination},
    limits::Limits,
    program::{Language, Program},
    sandbox::Sandbox,
};
use oxyde_firecracker::{Assets, FirecrackerSandbox};

fn run_with(source: &str, stdin: &str, limits: Limits) -> Execution {
    let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../images/out");
    let sandbox = FirecrackerSandbox::new(Assets::in_directory(&images)).unwrap();
    let program = Program {
        language: Language::Python,
        source: source.into(),
    };
    sandbox.run(&program, stdin.as_bytes(), &limits).unwrap()
}

fn run(source: &str) -> Execution {
    run_with(source, "", Limits::default())
}

fn stdout(execution: &Execution) -> &str {
    str::from_utf8(&execution.stdout).unwrap().trim_end()
}

#[test]
#[ignore = "demande KVM et images/out"]
fn a_program_reads_stdin_and_writes_both_outputs() {
    let execution = run_with(
        "import sys; print(input()[::-1]); print('note', file=sys.stderr); sys.exit(3)",
        "abc\n",
        Limits::default(),
    );

    assert_eq!(execution.termination, Termination::Exited(3));
    assert_eq!(stdout(&execution), "cba");
    assert_eq!(execution.stderr, b"note\n");
    assert!(execution.cpu_ms > 0);
}

#[test]
#[ignore = "demande KVM et images/out"]
fn a_busy_loop_hits_the_cpu_limit() {
    let execution = run("while True: pass");

    assert_eq!(execution.termination, Termination::TimeLimit);
    assert!((1_000..1_500).contains(&execution.cpu_ms), "{execution:?}");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn a_sleeping_program_hits_the_wall_limit() {
    let execution = run("import time; time.sleep(60)");

    assert_eq!(execution.termination, Termination::TimeLimit);
    assert!(execution.cpu_ms < 1_000, "{execution:?}");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn a_flood_of_output_is_cut_at_the_limit() {
    let execution = run("while True: print('x' * 1000)");

    assert_eq!(execution.termination, Termination::OutputLimit);
    assert_eq!(execution.stdout.len(), 64 * 1_024);
}

#[test]
#[ignore = "demande KVM et images/out"]
fn a_fork_bomb_is_contained() {
    let execution = run("import os\nwhile True: os.fork()");

    assert!(
        matches!(
            execution.termination,
            Termination::Exited(1) | Termination::TimeLimit
        ),
        "{execution:?}"
    );
}

#[test]
#[ignore = "demande KVM et images/out"]
fn text_is_utf8_by_default() {
    let execution = run_with("print(input() + ' reçu')", "été 🦀\n", Limits::default());

    assert_eq!(stdout(&execution), "été 🦀 reçu", "{execution:?}");
}
