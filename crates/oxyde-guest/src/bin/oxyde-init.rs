//! Premier processus d'une machine jetable.
//!
//! Lancé par le noyau de la machine, il monte le strict nécessaire, exécute le
//! programme sous surveillance, écrit le résultat et éteint la machine.
//!
//! Il se relance lui-même avec l'argument `exec` pour abandonner ses
//! privilèges juste avant de céder la place au programme non fiable.

use std::{
    error::Error,
    fs::{self, File, OpenOptions, Permissions},
    io::{self, Read, Write},
    os::unix::{
        fs::PermissionsExt,
        process::{CommandExt, ExitStatusExt},
    },
    path::Path,
    process::{Command, ExitStatus, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use oxyde_core::{
    execution::{Execution, Termination},
    limits::Limits,
    program::Language,
};
use oxyde_guest::protocol::{self, Job};
use rustix::{
    mount::{MountFlags, mount},
    process::{Gid, Uid},
    system::{RebootCommand, reboot},
    thread::{set_no_new_privs, set_thread_groups, set_thread_res_gid, set_thread_res_uid},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const JOB_DISK: &str = "/dev/vdb";
const RESULT_DISK: &str = "/dev/vdc";
const MAX_JOB_BYTES: usize = 64 * 1_024 * 1_024;

const CGROUP_ROOT: &str = "/cgroup";
const CGROUP: &str = "/cgroup/job";

/// Dossier réservé à root en écriture, qui reçoit la tâche.
const WORK: &str = "/work";
const SOURCE: &str = "/work/source";
const STDIN: &str = "/work/stdin";
/// Existe si le programme n'a pas pu être lancé. Seul root peut le créer.
const LAUNCH_FAILURE: &str = "/work/failure";

/// Utilisateur `nobody`.
const NOBODY: u32 = 65_534;
const POLL: Duration = Duration::from_millis(2);

fn main() {
    if std::env::args().nth(1).as_deref() == Some("exec") {
        // Ne revient qu'en cas d'échec.
        let error = exec_untrusted();
        let _ = fs::write(LAUNCH_FAILURE, format!("{error}"));
        return;
    }

    // Sans résultat écrit, l'hôte conclut à une panne : c'est voulu.
    if let Err(error) = supervise() {
        eprintln!("oxyde-init : {error}");
    }
    let _ = reboot(RebootCommand::Restart);
}

fn supervise() -> Result<()> {
    mount_filesystems()?;
    harden_kernel()?;
    let job = read_job()?;
    prepare(&job)?;
    warm_up(job.program.language)?;
    let execution = execute(&job.limits)?;

    let mut disk = OpenOptions::new().write(true).open(RESULT_DISK)?;
    disk.write_all(&protocol::encode(&execution)?)?;
    disk.sync_all()?;
    Ok(())
}

fn read_job() -> Result<Job> {
    Ok(protocol::decode(File::open(JOB_DISK)?, MAX_JOB_BYTES)?)
}

fn mount_filesystems() -> io::Result<()> {
    let strict = MountFlags::NOSUID | MountFlags::NODEV | MountFlags::NOEXEC;
    mount("proc", "/proc", "proc", strict, c"hidepid=2")?;
    mount("cgroup2", CGROUP_ROOT, "cgroup2", strict, None)?;
    mount("tmpfs", WORK, "tmpfs", strict, c"mode=0755")?;
    mount(
        "tmpfs",
        "/tmp",
        "tmpfs",
        strict,
        c"mode=1777,size=16m,nr_inodes=1024",
    )?;
    Ok(())
}

/// Ferme des fonctions du noyau inutiles à un exercice et souvent liées à des
/// failles. Un réglage absent est une erreur : mieux vaut une panne visible
/// qu'une protection perdue en silence.
fn harden_kernel() -> io::Result<()> {
    for (setting, value) in [
        ("user/max_user_namespaces", "0"),
        ("kernel/io_uring_disabled", "2"),
    ] {
        fs::write(Path::new("/proc/sys").join(setting), value)?;
    }
    Ok(())
}

fn prepare(job: &Job) -> io::Result<()> {
    fs::write(SOURCE, &job.program.source)?;
    fs::set_permissions(SOURCE, Permissions::from_mode(0o444))?;
    fs::write(STDIN, &job.stdin)?;
    fs::set_permissions(STDIN, Permissions::from_mode(0o400))?;

    fs::write(
        Path::new(CGROUP_ROOT).join("cgroup.subtree_control"),
        "+cpu +memory +pids",
    )?;
    fs::create_dir(CGROUP)?;
    // Sans cela, une allocation démesurée échoue d'emblée et passe pour une
    // erreur du programme au lieu d'un dépassement de mémoire.
    fs::write("/proc/sys/vm/overcommit_memory", "1")?;
    let memory = job.limits.memory_mb.saturating_mul(1_024 * 1_024);
    cgroup_write("memory.max", &memory.to_string())?;
    // Tuer tout le groupe évite de juger un programme à moitié mort.
    cgroup_write("memory.oom.group", "1")?;
    cgroup_write("pids.max", &job.limits.processes.to_string())?;
    Ok(())
}

/// Charge l'interpréteur en mémoire avant l'exécution surveillée.
///
/// Un fichier en cache est compté dans le cgroup qui le lit en premier. Lus par
/// le programme, ceux de l'interpréteur seraient évincés puis relus sans fin
/// une fois sa mémoire pleine, et le dépassement passerait pour une lenteur.
fn warm_up(language: Language) -> io::Result<()> {
    let status = interpreter(language)?.args(["-c", "pass"]).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "interpréteur en panne : {status}"
        )))
    }
}

/// Prépare l'interpréteur d'un langage, sans environnement hérité.
fn interpreter(language: Language) -> io::Result<Command> {
    let mut command = match language {
        Language::Python => {
            let mut command = Command::new("/usr/bin/python3");
            command.args(["-I", "-B"]);
            command
        }
        _ => return Err(io::Error::other("langage absent de cette image")),
    };
    command.current_dir("/tmp").env_clear();
    Ok(command)
}

/// Exécute le programme et applique les limites de temps et de sortie.
fn execute(limits: &Limits) -> Result<Execution> {
    let started = Instant::now();
    let mut child = Command::new("/proc/self/exe")
        .arg("exec")
        .stdin(File::open(STDIN)?)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let overflow = Arc::new(AtomicBool::new(false));
    let max_output = limits.output_kb.saturating_mul(1_024);
    let stdout = capture(child.stdout.take(), max_output, &overflow);
    let stderr = capture(child.stderr.take(), max_output, &overflow);

    let cpu_limit = Duration::from_millis(limits.cpu_ms);
    let wall_limit = Duration::from_millis(limits.wall_ms);
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        timed_out = cpu_time()? >= cpu_limit || started.elapsed() >= wall_limit;
        if timed_out || overflow.load(Ordering::Relaxed) {
            break None;
        }
        thread::sleep(POLL);
    };

    // Emporte aussi les processus laissés en arrière-plan, ce qui ferme les
    // tubes et libère les threads de lecture.
    cgroup_write("cgroup.kill", "1")?;
    child.wait()?;
    let stdout = stdout.join().map_err(|_| "lecture de stdout interrompue")?;
    let stderr = stderr.join().map_err(|_| "lecture de stderr interrompue")?;

    if let Ok(failure) = fs::read_to_string(LAUNCH_FAILURE) {
        return Err(format!("lancement impossible : {failure}").into());
    }

    let cpu = cpu_time()?;
    let termination = if cgroup_counter("memory.events", "oom_kill")? > 0 {
        Termination::MemoryLimit
    } else if overflow.load(Ordering::Relaxed) {
        Termination::OutputLimit
    } else if timed_out || cpu >= cpu_limit {
        Termination::TimeLimit
    } else {
        status.map_or(Termination::TimeLimit, termination_of)
    };
    Ok(Execution {
        termination,
        stdout,
        stderr,
        cpu_ms: u64::try_from(cpu.as_millis())?,
    })
}

fn termination_of(status: ExitStatus) -> Termination {
    match (status.code(), status.signal()) {
        (Some(code), _) => Termination::Exited(code),
        (None, signal) => Termination::Signaled(signal.unwrap_or_default()),
    }
}

/// Lit une sortie sans jamais dépasser `max` octets, et signale l'excès.
fn capture(
    pipe: Option<impl Read + Send + 'static>,
    max: u64,
    overflow: &Arc<AtomicBool>,
) -> JoinHandle<Vec<u8>> {
    let overflow = Arc::clone(overflow);
    thread::spawn(move || {
        let mut output = Vec::new();
        let Some(mut pipe) = pipe else { return output };
        // Une erreur de lecture équivaut à la fin de la sortie.
        let _ = pipe.by_ref().take(max).read_to_end(&mut output);
        if matches!(pipe.read(&mut [0]), Ok(1)) {
            overflow.store(true, Ordering::Relaxed);
        }
        output
    })
}

/// Abandonne tout privilège, puis devient le programme non fiable.
fn exec_untrusted() -> Box<dyn Error> {
    let drop_privileges = || -> Result<()> {
        cgroup_write("cgroup.procs", "0")?;
        let (uid, gid) = (Uid::from_raw(NOBODY), Gid::from_raw(NOBODY));
        set_thread_groups(&[])?;
        set_thread_res_gid(gid, gid, gid)?;
        // En dernier : sans root, les appels précédents seraient refusés.
        set_thread_res_uid(uid, uid, uid)?;
        set_no_new_privs(true)?;
        Ok(())
    };

    let mut command = match read_job().and_then(|job| Ok(interpreter(job.program.language)?)) {
        Ok(command) => command,
        Err(error) => return error,
    };
    if let Err(error) = drop_privileges() {
        return error;
    }
    command.arg(SOURCE).exec().into()
}

fn cgroup_write(file: &str, value: &str) -> io::Result<()> {
    fs::write(Path::new(CGROUP).join(file), value)
}

fn cpu_time() -> io::Result<Duration> {
    cgroup_counter("cpu.stat", "usage_usec").map(Duration::from_micros)
}

/// Lit une ligne `clé valeur` d'un fichier de cgroup.
fn cgroup_counter(file: &str, key: &str) -> io::Result<u64> {
    fs::read_to_string(Path::new(CGROUP).join(file))?
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(name, _)| *name == key)
        .and_then(|(_, value)| value.parse().ok())
        .ok_or_else(|| io::Error::other(format!("{key} introuvable dans {file}")))
}
