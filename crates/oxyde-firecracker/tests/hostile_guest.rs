//! Comportement de l'hôte face à une machine compromise.
//!
//! Firecracker est remplacé par un script : ces tests n'ont pas besoin de KVM.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use oxyde_core::{
    execution::{Execution, Termination},
    limits::Limits,
    program::{Language, Program},
    sandbox::{Sandbox, SandboxError},
};
use oxyde_firecracker::{Assets, FirecrackerSandbox};
use oxyde_guest::protocol;

const LIMITS: Limits = Limits {
    cpu_ms: 100,
    wall_ms: 100,
    memory_mb: 32,
    processes: 1,
    output_kb: 1,
};

fn run(script: &str, kernel: PathBuf) -> Result<Execution, SandboxError> {
    let firecracker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fake")
        .join(script);
    let sandbox = FirecrackerSandbox::new(Assets {
        rootfs: kernel.clone(),
        firecracker,
        kernel,
    })?;
    let program = Program {
        language: Language::Python,
        source: String::new(),
    };
    sandbox.run(&program, b"", &LIMITS)
}

/// Donne à l'hôte un disque de résultat choisi par l'attaquant.
fn replay(disk: &[u8]) -> Result<Execution, SandboxError> {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("disk");
    fs::write(&path, disk).unwrap();
    run("replay.sh", path)
}

fn execution(output_bytes: usize) -> Execution {
    Execution {
        termination: Termination::Exited(0),
        stdout: vec![b'x'; output_bytes],
        stderr: Vec::new(),
        cpu_ms: 1,
    }
}

#[test]
fn a_well_formed_result_is_accepted() {
    let disk = protocol::encode(&execution(1_024)).unwrap();

    assert_eq!(replay(&disk), Ok(execution(1_024)));
}

#[test]
fn a_corrupted_result_is_a_sandbox_failure() {
    for disk in [
        &[][..],
        &[0; 4_096],
        &[255; 4_096],
        b"\x08\0\0\0\0\0\0\0abc",
    ] {
        assert!(replay(disk).is_err(), "{disk:?}");
    }
}

#[test]
fn a_result_larger_than_the_limits_is_refused() {
    for output_bytes in [1_025, 2_048, 1 << 20] {
        let disk = protocol::encode(&execution(output_bytes)).unwrap();
        assert!(replay(&disk).is_err(), "{output_bytes}");
    }
}

#[test]
fn a_machine_that_never_stops_is_killed() {
    let started = Instant::now();

    let result = run("stuck.sh", "/dev/null".into());

    assert!(result.is_err());
    assert!(started.elapsed() < Duration::from_secs(10));
}
