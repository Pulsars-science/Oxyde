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
fn a_memory_hog_is_stopped() {
    let at_once = "x = b'x' * (1 << 30); print('non')";
    let little_by_little = "x = []\nwhile True: x.append(b'x' * 100_000)";

    for memory_mb in [32, 256] {
        for source in [at_once, little_by_little] {
            // Remplir 256 Mo peut dépasser une seconde sur un hôte lent. Cinq secondes
            // suffisent, sauf si le noyau tourne en rond au lieu d'arrêter.
            let limits = Limits {
                memory_mb,
                cpu_ms: 5_000,
                wall_ms: 10_000,
                ..Limits::default()
            };
            let execution = run_with(source, "", limits);
            println!("{memory_mb} Mo : {} ms, {source}", execution.cpu_ms);
            assert_eq!(execution.termination, Termination::MemoryLimit);
            assert_eq!(stdout(&execution), "");
        }
    }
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
fn a_background_process_does_not_outlive_the_program() {
    let execution = run("import os, time\nif os.fork() == 0: time.sleep(60)\nelse: print('fini')");

    assert_eq!(execution.termination, Termination::Exited(0));
    assert_eq!(stdout(&execution), "fini");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn the_only_network_interface_is_loopback() {
    let execution = run("import socket; print([n for _, n in socket.if_nameindex()])");

    assert_eq!(stdout(&execution), "['lo']");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn the_program_has_no_privilege() {
    let execution = run(r"
import os
status = dict(line.split(':', 1) for line in open('/proc/self/status'))
print(os.getresuid(), os.getresgid(), os.getgroups())
print(*(status[key].strip() for key in ('CapPrm', 'CapEff', 'CapAmb', 'NoNewPrivs')))
print(sorted(os.environ), sorted(map(int, os.listdir('/proc/self/fd')))[:3])
for path, mode in [
    ('/dev/vda', 'rb'), ('/dev/vdb', 'rb'), ('/dev/vdc', 'r+b'), ('/work/stdin', 'rb'),
    ('/work/failure', 'w'), ('/work/source', 'w'), ('/etc/oxyde', 'w'),
    ('/cgroup/job/memory.max', 'w'), ('/proc/1/environ', 'rb'),
]:
    try:
        open(path, mode)
        print('OUVERT', path)
    except OSError:
        pass
");

    assert_eq!(
        execution.termination,
        Termination::Exited(0),
        "{execution:?}"
    );
    assert_eq!(
        stdout(&execution),
        "(65534, 65534, 65534) (65534, 65534, 65534) []\n\
         0000000000000000 0000000000000000 0000000000000000 1\n\
         [] [0, 1, 2]"
    );
}

#[test]
#[ignore = "demande KVM et images/out"]
fn nothing_survives_from_one_run_to_the_next() {
    let source = "import os; print(os.listdir('/tmp')); open('/tmp/trace', 'w').write('x')";

    for _ in 0..2 {
        let execution = run(source);
        assert_eq!(execution.termination, Termination::Exited(0));
        assert_eq!(stdout(&execution), "[]");
    }
}

#[test]
#[ignore = "demande KVM et images/out"]
fn text_is_utf8_by_default() {
    let execution = run_with("print(input() + ' reçu')", "été 🦀\n", Limits::default());

    assert_eq!(stdout(&execution), "été 🦀 reçu", "{execution:?}");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn the_temporary_directory_cannot_grow_without_bound() {
    let execution = run(r"
import os
def fill(action):
    count = 0
    try:
        while True:
            action(count)
            count += 1
    except OSError as error:
        return count, error.errno
with open('/tmp/big', 'wb', buffering=0) as big:
    print(*fill(lambda _: big.write(bytes(1 << 20))))
os.remove('/tmp/big')
count, errno = fill(lambda i: open(f'/tmp/{i}', 'w').close())
print(count < 1024, errno)
");

    // 28 : ENOSPC, plus de place.
    assert_eq!(stdout(&execution), "16 28\nTrue 28", "{execution:?}");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn threads_count_as_processes() {
    let execution = run(r"
import threading, time
count = 1
try:
    while True:
        threading.Thread(target=time.sleep, args=(60,), daemon=True).start()
        count += 1
except RuntimeError:
    print(count, flush=True)
");

    assert_eq!(stdout(&execution), "16", "{execution:?}");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn a_detached_daemon_dies_with_the_program() {
    let execution = run(r"
import os, time
if os.fork() == 0:
    os.setsid()
    if os.fork() == 0:
        time.sleep(60)
    os._exit(0)
print('fini')
");

    assert_eq!(execution.termination, Termination::Exited(0));
    assert_eq!(stdout(&execution), "fini");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn outputs_can_be_closed_or_flooded_together() {
    let closed = run("import os; os.close(1); os.close(2)");
    assert_eq!(closed.termination, Termination::Exited(0), "{closed:?}");

    let flooded = run("import os\nwhile True: os.write(1, b'x' * 999); os.write(2, b'y' * 999)");
    assert_eq!(flooded.termination, Termination::OutputLimit);
    assert!(flooded.stdout.len() <= 64 * 1_024 && flooded.stderr.len() <= 64 * 1_024);
}

#[test]
#[ignore = "demande KVM et images/out"]
fn a_large_input_can_be_read_or_ignored() {
    let input = "x".repeat(5_000_000);

    let read = run_with(
        "import sys; print(len(sys.stdin.read()))",
        &input,
        Limits::default(),
    );
    assert_eq!(stdout(&read), "5000000", "{read:?}");

    let ignored = run_with("print('ok')", &input, Limits::default());
    assert_eq!(stdout(&ignored), "ok", "{ignored:?}");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn dangerous_system_calls_are_refused() {
    let execution = run(r"
import ctypes, os
libc = ctypes.CDLL(None, use_errno=True)
calls = {
    'mount': lambda: libc.mount(b'tmpfs', b'/tmp', b'tmpfs', 0, None),
    'ptrace': lambda: libc.ptrace(16, 1, 0, 0),
    'reboot': lambda: libc.reboot(0x1234567),
    'user namespace': lambda: libc.unshare(0x10000000),
    'network namespace': lambda: libc.unshare(0x40000000),
    'bpf': lambda: libc.syscall(321, 0, bytes(128), 128),
    'io_uring': lambda: libc.syscall(425, 1, ctypes.create_string_buffer(120)),
    'kill init': lambda: libc.kill(1, 9),
    'setuid': lambda: libc.setuid(0),
}
for name, call in calls.items():
    if call() != -1:
        print('PERMIS', name)
print('fini', os.getuid())
");

    assert_eq!(stdout(&execution), "fini 65534", "{execution:?}");
}

#[test]
#[ignore = "demande KVM et images/out"]
fn machines_running_together_do_not_mix() {
    std::thread::scope(|scope| {
        for id in 0..4 {
            scope.spawn(move || {
                let input = id.to_string();
                let execution = run_with("print(input() * 3)", &input, Limits::default());
                assert_eq!(stdout(&execution), input.repeat(3), "{execution:?}");
            });
        }
    });
}
