//! Native transport for a runner selected by the host operator.
//! A project or a graph plugin manifest cannot launch an executable.

use super::{decode, encode, Frame, Reply, Runtime, MAX_MESSAGE_BYTES};
use crate::model::Result;
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{mpsc, Mutex},
    time::Duration,
};

struct Call {
    request: Vec<u8>,
    response: mpsc::SyncSender<Result<Vec<u8>>>,
}

pub struct Runner {
    provider: String,
    child: Mutex<Child>,
    queue: mpsc::SyncSender<Call>,
}

impl Runner {
    pub fn start(provider: &str, executable: &Path) -> Result<Self> {
        if !crate::plugins::valid_name(provider)
            || !executable.is_absolute()
            || !executable.is_file()
        {
            return Err(
                "Pixel runner requires a trusted absolute executable path and provider ID".into(),
            );
        }
        let mut command = Command::new(executable);
        command
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = command
            .spawn()
            .map_err(|_| "Could not start pixel runner")?;
        let mut input = child.stdin.take().expect("piped input");
        let mut output = BufReader::new(child.stdout.take().expect("piped output"));
        let (queue, calls) = mpsc::sync_channel::<Call>(1);
        let worker = std::thread::Builder::new()
            .name("schema-pixel-extension".into())
            .spawn(move || {
                for call in calls {
                    let reply = (|| {
                        input
                            .write_all(&call.request)
                            .and_then(|_| input.write_all(b"\n"))
                            .and_then(|_| input.flush())
                            .map_err(|_| "Pixel runner request pipe disconnected")?;
                        let mut reply = Vec::new();
                        output
                            .by_ref()
                            .take(MAX_MESSAGE_BYTES as u64 + 1)
                            .read_until(b'\n', &mut reply)
                            .map_err(|_| "Pixel runner reply pipe disconnected")?;
                        if reply.pop() != Some(b'\n') {
                            return Err("Pixel runner returned an incomplete or oversized frame");
                        }
                        Ok(reply)
                    })();
                    let failed = reply.is_err();
                    let _ = call.response.try_send(reply.map_err(str::to_owned));
                    if failed {
                        break;
                    }
                }
            });
        if worker.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Could not start pixel runner I/O thread".into());
        }
        let runner = Self {
            provider: provider.into(),
            child: Mutex::new(child),
            queue,
        };
        let hello = runner.call(
            br#"{"protocol":1,"request":"handshake"}"#.to_vec(),
            Duration::from_secs(3),
        )?;
        let hello: serde_json::Value =
            serde_json::from_slice(&hello).map_err(|_| "Invalid pixel runner handshake")?;
        if hello["protocol"] != 1 || hello["id"] != provider {
            return Err("Pixel runner handshake differs from configured identity".into());
        }
        Ok(runner)
    }

    pub fn process_id(&self) -> Result<u32> {
        self.child
            .lock()
            .map(|child| child.id())
            .map_err(|_| "Pixel runner process unavailable".into())
    }

    fn call(&self, request: Vec<u8>, deadline: Duration) -> Result<Vec<u8>> {
        let (response, pending) = mpsc::sync_channel(1);
        self.queue
            .try_send(Call { request, response })
            .map_err(|_| "Pixel runner unavailable")?;
        match pending.recv_timeout(deadline) {
            Ok(reply) => reply,
            Err(_) => {
                if let Ok(mut child) = self.child.lock() {
                    let _ = child.kill();
                }
                Err("Pixel runner missed its deadline".into())
            }
        }
    }
}

impl Runtime for Runner {
    fn draw(&self, provider: &str, frame: &Frame<'_>, deadline: Duration) -> Result<Reply> {
        if provider != self.provider {
            return Err("Pixel provider unavailable".into());
        }
        decode(&self.call(encode(frame)?, deadline)?)
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        if let Ok(child) = self.child.get_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
