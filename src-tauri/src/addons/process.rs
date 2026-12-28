//! Un proceso de Python con el anfitrión de addons dentro.

use std::path::Path;
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

use super::protocol::{Incoming, Outgoing};
use crate::errors::Result;

#[derive(Clone)]
pub struct Input(mpsc::UnboundedSender<Vec<u8>>);

impl Input {
    /// Si el proceso ya no está, el mensaje se pierde sin más.
    pub fn send(&self, message: &Outgoing<'_>) {
        if let Ok(mut line) = serde_json::to_vec(message) {
            line.push(b'\n');
            self.0.send(line).ok();
        }
    }
}

/// Al soltarlo muere el proceso y todo lo que haya abierto.
pub struct Process {
    pub input: Input,
    pub output: mpsc::UnboundedReceiver<Incoming>,
    _job: Job,
}

impl Process {
    pub fn spawn(python: &Path, script: &Path, home: &Path) -> Result<Self> {
        let mut command = Command::new(python);
        command
            .arg(script)
            .arg(home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        // Lo que el usuario tenga configurado para su Python no afecta a este.
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("PYTHON") {
                command.env_remove(name);
            }
        }
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let job = Job::holding(&child)?;
        let missing = || std::io::Error::other("el proceso no tiene tuberías");
        let mut stdin = child.stdin.take().ok_or_else(missing)?;
        let stdout = child.stdout.take().ok_or_else(missing)?;
        let (input, mut lines) = mpsc::unbounded_channel::<Vec<u8>>();
        let (sender, output) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(line) = lines.recv().await {
                if stdin.write_all(&line).await.is_err() || stdin.flush().await.is_err() {
                    return;
                }
            }
        });
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                match serde_json::from_str(&line) {
                    Ok(message) => {
                        if sender.send(message).is_err() {
                            break;
                        }
                    }
                    Err(error) => tracing::warn!(
                        line = error.line(),
                        column = error.column(),
                        "mensaje no válido de un addon"
                    ),
                }
            }
            // `child` vive aquí para que `kill_on_drop` no actúe antes de tiempo.
            drop(sender);
            child.wait().await.ok();
        });
        Ok(Self {
            input: Input(input),
            output,
            _job: job,
        })
    }
}

/// Objeto de trabajo de Windows: ata a los descendientes (el servidor de
/// torrents, por ejemplo) a la vida de VELA, aunque VELA se cierre de golpe.
#[cfg(windows)]
struct Job(windows::Win32::Foundation::HANDLE);

// SAFETY: el identificador solo se usa para cerrarlo, una vez, en `drop`.
#[cfg(windows)]
unsafe impl Send for Job {}
#[cfg(windows)]
unsafe impl Sync for Job {}

#[cfg(windows)]
impl Job {
    fn holding(child: &tokio::process::Child) -> Result<Self> {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject,
        };

        let failed = |error: windows::core::Error| std::io::Error::other(error.message());
        let process = child
            .raw_handle()
            .ok_or_else(|| std::io::Error::other("el proceso ya ha terminado"))?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: `limits` vive durante toda la llamada y el tamaño es el suyo;
        // `process` es válido porque `child` sigue prestado.
        unsafe {
            let job = Self(CreateJobObjectW(None, None).map_err(failed)?);
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
            .map_err(failed)?;
            AssignProcessToJobObject(job.0, HANDLE(process)).map_err(failed)?;
            Ok(job)
        }
    }
}

#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: es el único dueño del identificador.
        unsafe { windows::Win32::Foundation::CloseHandle(self.0) }.ok();
    }
}

#[cfg(not(windows))]
struct Job;

#[cfg(not(windows))]
impl Job {
    fn holding(_child: &tokio::process::Child) -> Result<Self> {
        Ok(Self)
    }
}
