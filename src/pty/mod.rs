//! Spawning, resizing, reading and writing a child on `portable-pty`.
//!
//! One `Pty` is one child process on a pseudo terminal. It hands out a reader for
//! the child's output and a bounded write queue for its input, and it keeps the
//! master and the child so the size can change and the exit status can be read.
//!
//! Input goes through a queue and a writer thread, not straight to the pty. A
//! program that stops reading cannot block the event loop, and the queue has a
//! fixed depth, so a paste cannot grow our memory without limit.

use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

/// How many write chunks may wait for the pty before a write blocks.
const QUEUE_CHUNKS: usize = 64;

/// The size of one cell, in pixels. The pty reports the grid in pixels too, and
/// programs such as `vim` use it to decide how much to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSize {
    pub width: u16,
    pub height: u16,
}

/// The direct path for small writes such as key presses. The pty is non-blocking,
/// and the shared lock keeps the writer thread and the event loop from interleaving
/// pieces of different writes.
#[cfg(unix)]
struct Direct {
    fd: i32,
    lock: Arc<Mutex<()>>,
}

/// A handle that writes to the child through a bounded queue.
///
/// Cloning it gives another handle to the same queue. It is `Write`, so the
/// emulator can own one and the session can keep another for pasted text.
#[derive(Clone)]
pub struct WriteQueue {
    sender: SyncSender<Vec<u8>>,
    pending: Arc<AtomicUsize>,
    #[cfg(unix)]
    direct: Option<Arc<Direct>>,
}

impl Write for WriteQueue {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        // A small write with an idle queue goes straight to the pty, so a key
        // press does not wait for the writer thread to wake up. Larger writes and
        // writes behind queued data keep the bounded queue and its backpressure.
        #[cfg(unix)]
        if bytes.len() <= 64 && self.pending.load(Ordering::Acquire) == 0 {
            if let Some(direct) = &self.direct {
                if let Ok(_held) = direct.lock.try_lock() {
                    let written = unsafe {
                        libc::write(
                            direct.fd,
                            bytes.as_ptr().cast::<libc::c_void>(),
                            bytes.len(),
                        )
                    };
                    if written == bytes.len() as isize {
                        return Ok(bytes.len());
                    }
                    if written > 0 {
                        return self.enqueue(&bytes[written as usize..]);
                    }
                    if written < 0 {
                        let err = io::Error::last_os_error();
                        if err.kind() != io::ErrorKind::WouldBlock
                            && err.kind() != io::ErrorKind::Interrupted
                        {
                            return Err(err);
                        }
                    }
                    // The pty had no room or the write was interrupted: queue the
                    // bytes while still holding the lock, so they stay in order.
                    return self.enqueue(bytes);
                }
            }
        }
        self.enqueue(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        // The writer thread flushes after every chunk, and a direct write is in
        // the pty already.
        Ok(())
    }
}

impl WriteQueue {
    /// Puts bytes on the bounded queue, counting the chunk as pending until the
    /// writer thread has written it.
    fn enqueue(&self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.fetch_add(1, Ordering::Release);
        if self.sender.send(bytes.to_vec()).is_err() {
            self.pending.fetch_sub(1, Ordering::Release);
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "the pty writer stopped",
            ));
        }
        Ok(bytes.len())
    }
}

/// One child process on a pseudo terminal.
pub struct Pty {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    reader: Option<Box<dyn Read + Send>>,
    writer: Option<JoinHandle<()>>,
}

impl Pty {
    /// Starts `program` with `args` on a new pty of `cols` x `rows` cells.
    ///
    /// Returns the pty and a write queue for the child's input.
    pub fn spawn(
        program: &str,
        args: &[String],
        cols: u16,
        rows: u16,
        cell: CellSize,
    ) -> Result<(Self, WriteQueue), String> {
        Self::spawn_with_env(program, args, &[], cols, rows, cell)
    }

    /// Starts `program` with extra environment values on a new pty. The child inherits
    /// the rest of our environment. The values are inherited by the child and are never
    /// logged.
    pub fn spawn_with_env(
        program: &str,
        args: &[String],
        env: &[(String, String)],
        cols: u16,
        rows: u16,
        cell: CellSize,
    ) -> Result<(Self, WriteQueue), String> {
        Self::spawn_with_env_in(program, args, env, None, cols, rows, cell)
    }

    /// Starts `program` in `cwd` when one is given, and on a new pty. The child inherits
    /// the rest of our environment.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_with_env_in(
        program: &str,
        args: &[String],
        env: &[(String, String)],
        cwd: Option<&std::path::Path>,
        cols: u16,
        rows: u16,
        cell: CellSize,
    ) -> Result<(Self, WriteQueue), String> {
        let pair = native_pty_system()
            .openpty(size(cols, rows, cell))
            .map_err(|err| format!("cannot open a pty: {err}"))?;
        let mut command = CommandBuilder::new(program);
        command.args(args);
        if let Some(dir) = cwd {
            command.cwd(dir);
        }
        // The child inherits our environment, so the shell sees the same PATH as the
        // terminal that started it. These two say what kind of terminal it is.
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        for (name, value) in env {
            command.env(name, value);
        }
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|err| format!("cannot start {program}: {err}"))?;
        // The slave side belongs to the child now. Keeping it open here would stop
        // the reader from ever seeing end of file.
        drop(pair.slave);
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| format!("cannot read from the pty: {err}"))?;
        let mut writer = pair
            .master
            .take_writer()
            .map_err(|err| format!("cannot write to the pty: {err}"))?;
        #[cfg(unix)]
        let raw_fd = pair.master.as_raw_fd();
        #[cfg(unix)]
        if let Some(fd) = raw_fd {
            set_nonblocking(fd)?;
        }
        let (sender, queue) = mpsc::sync_channel::<Vec<u8>>(QUEUE_CHUNKS);
        let pending = Arc::new(AtomicUsize::new(0));
        let lock = Arc::new(Mutex::new(()));
        let writer_pending = Arc::clone(&pending);
        let writer_lock = Arc::clone(&lock);
        let handle = thread::Builder::new()
            .name("pty-writer".to_string())
            .spawn(move || {
                #[cfg(unix)]
                let fd = raw_fd;
                #[cfg(not(unix))]
                let fd = None;
                write_loop(&mut writer, queue, writer_pending, writer_lock, fd)
            })
            .map_err(|err| format!("cannot start the writer thread: {err}"))?;
        #[cfg(unix)]
        let direct = raw_fd.map(|fd| {
            Arc::new(Direct {
                fd,
                lock: Arc::clone(&lock),
            })
        });
        Ok((
            Self {
                master: pair.master,
                child,
                reader: Some(reader),
                writer: Some(handle),
            },
            WriteQueue {
                sender,
                pending,
                #[cfg(unix)]
                direct,
            },
        ))
    }

    /// Takes the reader for the child's output. It can be taken once.
    pub fn take_reader(&mut self) -> Option<Box<dyn Read + Send>> {
        self.reader.take()
    }

    /// The master file descriptor, on platforms that have one.
    pub fn raw_fd(&self) -> Option<i32> {
        #[cfg(unix)]
        {
            self.master.as_raw_fd()
        }
        #[cfg(not(unix))]
        {
            None
        }
    }

    /// Sets the grid size. The child gets `SIGWINCH` and sees the new size.
    pub fn resize(&mut self, cols: u16, rows: u16, cell: CellSize) -> Result<(), String> {
        self.master
            .resize(size(cols, rows, cell))
            .map_err(|err| format!("cannot resize the pty: {err}"))
    }

    /// The child's process id, when the platform gives one. The pane's current
    /// directory is read from it.
    pub fn pid(&self) -> Option<u32> {
        self.child.process_id()
    }

    /// The exit code, once the child has ended.
    pub fn try_wait(&mut self) -> Result<Option<u32>, String> {
        match self.child.try_wait() {
            Ok(Some(status)) => Ok(Some(status.exit_code())),
            Ok(None) => Ok(None),
            Err(err) => Err(format!("cannot read the child's state: {err}")),
        }
    }

    /// Ends the child. The writer thread stops on its own when the last write
    /// handle is dropped, so it is not joined here: the emulator still holds one
    /// while this runs, and joining would wait for a queue that cannot close yet.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        self.writer.take();
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(unix)]
fn set_nonblocking(fd: i32) -> Result<(), String> {
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(format!(
            "cannot read the pty flags: {}",
            io::Error::last_os_error()
        ));
    }
    if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(format!(
            "cannot make the pty non-blocking: {}",
            io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn write_loop(
    writer: &mut Box<dyn Write + Send>,
    queue: Receiver<Vec<u8>>,
    pending: Arc<AtomicUsize>,
    lock: Arc<Mutex<()>>,
    fd: Option<i32>,
) {
    while let Ok(chunk) = queue.recv() {
        let ok = {
            let _guard = match lock.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            write_chunk(writer, &chunk, fd)
        };
        pending.fetch_sub(1, Ordering::Release);
        if !ok {
            break;
        }
    }
}

fn write_chunk(writer: &mut Box<dyn Write + Send>, chunk: &[u8], fd: Option<i32>) -> bool {
    #[cfg(unix)]
    if let Some(fd) = fd {
        return write_all_fd(fd, chunk);
    }
    #[cfg(not(unix))]
    let _ = fd;
    writer.write_all(chunk).is_ok() && writer.flush().is_ok()
}

#[cfg(unix)]
fn write_all_fd(fd: i32, bytes: &[u8]) -> bool {
    let mut offset = 0;
    while offset < bytes.len() {
        let written = unsafe {
            libc::write(
                fd,
                bytes[offset..].as_ptr().cast::<libc::c_void>(),
                bytes.len() - offset,
            )
        };
        if written > 0 {
            offset += written as usize;
            continue;
        }
        if written == 0 {
            return false;
        }
        let err = io::Error::last_os_error();
        match err.kind() {
            io::ErrorKind::Interrupted => continue,
            io::ErrorKind::WouldBlock => {
                let mut poll_fd = libc::pollfd {
                    fd,
                    events: libc::POLLOUT,
                    revents: 0,
                };
                let ready = unsafe { libc::poll(&mut poll_fd, 1, -1) };
                if ready < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                if ready <= 0 {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

fn size(cols: u16, rows: u16, cell: CellSize) -> PtySize {
    PtySize {
        rows: rows.max(1),
        cols: cols.max(1),
        pixel_width: cols.saturating_mul(cell.width),
        pixel_height: rows.saturating_mul(cell.height),
    }
}
