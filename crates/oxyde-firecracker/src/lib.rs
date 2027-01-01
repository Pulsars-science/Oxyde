//! Sandbox reposant sur Firecracker : une microVM neuve par exécution.
//!
//! La machine n'a aucune interface réseau. Elle ne voit que trois disques : le
//! système et la tâche, en lecture seule, et un disque de résultat de taille
//! fixe, que l'hôte lit après l'extinction.

use std::{
    error::Error,
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

use oxyde_core::{
    execution::Execution,
    limits::Limits,
    program::Program,
    sandbox::{Build, Sandbox, SandboxError},
};
use oxyde_guest::protocol::{self, Job};
use serde_json::json;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const SECTOR_BYTES: usize = 512;
/// Place réservée sur le disque de résultat en plus des deux sorties.
const RESULT_OVERHEAD_BYTES: u64 = 4_096;
/// Mémoire du noyau et du système invités, en plus de celle du programme.
const SYSTEM_MEMORY_MB: u64 = 96;
/// Temps accordé au démarrage et à l'extinction, en plus du temps réel.
const LIFECYCLE_MARGIN: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(2);

/// Console série désactivée : la machine pourrait sinon remplir la sortie de
/// Firecracker. `reboot=k panic=-1` éteint la machine, même après un crash.
/// Les options `i8042` évitent une demi-seconde de recherche d'un clavier.
const BOOT_ARGS: &str = "ro init=/sbin/oxyde-init reboot=k panic=-1 quiet loglevel=1 \
    8250.nr_uarts=0 i8042.noaux i8042.nomux i8042.dumbkbd";

/// Fichiers nécessaires pour démarrer une machine.
#[derive(Debug, Clone)]
pub struct Assets {
    /// Exécutable Firecracker.
    pub firecracker: PathBuf,
    /// Noyau Linux invité, non compressé.
    pub kernel: PathBuf,
    /// Système de fichiers ext4 contenant `oxyde-init` et Python.
    pub rootfs: PathBuf,
}

impl Assets {
    /// Désigne les fichiers produits par `images/build.sh` dans `directory`.
    #[must_use]
    pub fn in_directory(directory: &Path) -> Self {
        Self {
            firecracker: directory.join("firecracker"),
            kernel: directory.join("vmlinux"),
            rootfs: directory.join("python.ext4"),
        }
    }
}

/// Sandbox démarrant une microVM par exécution.
#[derive(Debug, Clone)]
pub struct FirecrackerSandbox {
    assets: Assets,
}

impl FirecrackerSandbox {
    /// Crée une sandbox à partir de fichiers existants.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si un des fichiers est introuvable.
    pub fn new(assets: Assets) -> std::result::Result<Self, SandboxError> {
        let absolute = |path: &Path| {
            path.canonicalize()
                .map_err(|error| SandboxError::new(format!("{} : {error}", path.display())))
        };
        Ok(Self {
            assets: Assets {
                firecracker: absolute(&assets.firecracker)?,
                kernel: absolute(&assets.kernel)?,
                rootfs: absolute(&assets.rootfs)?,
            },
        })
    }

    fn run_machine(&self, program: &Program, stdin: &[u8], limits: &Limits) -> Result<Execution> {
        // Dossier privé (0700), effacé à la fin de la fonction.
        let directory = tempfile::Builder::new().prefix("oxyde-").tempdir()?;
        let path = |name: &str| directory.path().join(name);

        let mut job = protocol::encode(&Job {
            program: program.clone(),
            stdin: stdin.to_vec(),
            limits: *limits,
        })?;
        job.resize(job.len().next_multiple_of(SECTOR_BYTES), 0);
        fs::write(path("job"), job)?;

        let result_bytes = limits
            .output_kb
            .checked_mul(2 * 1_024)
            .and_then(|bytes| bytes.checked_add(RESULT_OVERHEAD_BYTES))
            .ok_or("limite de sortie démesurée")?;
        File::create_new(path("result"))?.set_len(result_bytes)?;

        let config = self.machine_config(&path("job"), &path("result"), limits);
        fs::write(path("config"), config.to_string())?;

        let child = Command::new(&self.assets.firecracker)
            .args(["--no-api", "--config-file"])
            .arg(path("config"))
            .env_clear()
            .current_dir(directory.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let lifetime = Duration::from_millis(limits.wall_ms).saturating_add(LIFECYCLE_MARGIN);
        let status = Machine(child).wait(lifetime)?;

        let max_bytes = usize::try_from(result_bytes)?;
        let execution: Execution = protocol::decode(File::open(path("result"))?, max_bytes)
            .map_err(|error| format!("résultat illisible ({error}), Firecracker : {status}"))?;

        // `oxyde-init` coupe déjà les sorties : un excès trahit une machine
        // compromise, dont plus rien n'est digne de confiance.
        let max_output = limits.output_kb.saturating_mul(1_024);
        if [&execution.stdout, &execution.stderr]
            .iter()
            .any(|output| output.len() as u64 > max_output)
        {
            return Err("la machine a renvoyé plus de sortie que permis".into());
        }
        Ok(execution)
    }

    fn machine_config(&self, job: &Path, result: &Path, limits: &Limits) -> serde_json::Value {
        let drive = |id: &str, path: &Path, read_only: bool| {
            json!({
                "drive_id": id,
                "path_on_host": path,
                "is_root_device": id == "rootfs",
                "is_read_only": read_only,
            })
        };
        json!({
            "boot-source": {
                "kernel_image_path": self.assets.kernel,
                "boot_args": BOOT_ARGS,
            },
            "drives": [
                drive("rootfs", &self.assets.rootfs, true),
                drive("job", job, true),
                drive("result", result, false),
            ],
            "machine-config": {
                "vcpu_count": 1,
                "mem_size_mib": limits.memory_mb.saturating_add(SYSTEM_MEMORY_MB),
            },
        })
    }
}

impl Sandbox for FirecrackerSandbox {
    type Artifact = Program;

    /// Python n'a pas d'étape de compilation : le programme est gardé tel quel.
    fn build(&self, program: &Program) -> std::result::Result<Build<Program>, SandboxError> {
        Ok(Build::Ready(program.clone()))
    }

    fn run(
        &self,
        program: &Program,
        stdin: &[u8],
        limits: &Limits,
    ) -> std::result::Result<Execution, SandboxError> {
        self.run_machine(program, stdin, limits)
            .map_err(|error| SandboxError::new(error.to_string()))
    }
}

/// Processus Firecracker, tué s'il est abandonné en cours de route.
struct Machine(Child);

impl Machine {
    fn wait(mut self, lifetime: Duration) -> Result<ExitStatus> {
        let deadline = Instant::now() + lifetime;
        loop {
            if let Some(status) = self.0.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err("la machine ne s'est pas éteinte à temps".into());
            }
            thread::sleep(POLL);
        }
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        // Sans effet si le processus est déjà terminé.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
