//! One terminal: a pty, an emulator, and the thread that moves bytes between them.
//!
//! The reader thread never touches the emulator. It sends chunks over a bounded
//! channel and wakes the event loop; the loop drains the channel and feeds the
//! emulator. A full channel blocks the reader, which is the backpressure that keeps
//! a fast program from growing our memory without limit.

use std::io::{Read, Write};

use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread::{self, JoinHandle};

use crate::emulator::{Emulator, Geometry, Key, Mods, Policy};
use crate::pty::{CellSize, Pty, WriteQueue};
use crate::theme::Theme;

/// How many chunks may wait for the event loop before the reader blocks.
const QUEUE_CHUNKS: usize = 256;
/// The largest read from the pty in one go.
const CHUNK_BYTES: usize = 8 * 1024;

/// One terminal in a pane.
pub struct Session {
    emulator: Emulator,
    pty: Pty,
    input: WriteQueue,
    chunks: Receiver<Vec<u8>>,
    reader: Option<JoinHandle<()>>,
    geometry: Geometry,
    cell: CellSize,
    exit_code: Option<u32>,
}

impl Session {
    /// Starts `program` in a pty of `geometry` cells and feeds its output to a new
    /// emulator. `wake` is called after every chunk, so the event loop can redraw.
    pub fn spawn(
        program: &str,
        args: &[String],
        geometry: Geometry,
        cell: CellSize,
        policy: Policy,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        Self::spawn_with_env(program, args, &[], geometry, cell, policy, wake)
    }

    /// Starts `program` with extra environment values, such as the askpass helper's
    /// entry name. The secret itself is not in the environment.
    pub fn spawn_with_env(
        program: &str,
        args: &[String],
        env: &[(String, String)],
        geometry: Geometry,
        cell: CellSize,
        policy: Policy,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        Self::spawn_with_env_in(program, args, env, None, geometry, cell, policy, wake)
    }

    /// Starts `program` in `cwd` when one is given, with extra environment values.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_with_env_in(
        program: &str,
        args: &[String],
        env: &[(String, String)],
        cwd: Option<&std::path::Path>,
        geometry: Geometry,
        cell: CellSize,
        policy: Policy,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let (mut pty, writer) = Pty::spawn_with_env_in(
            program,
            args,
            env,
            cwd,
            geometry.cols as u16,
            geometry.rows as u16,
            cell,
        )?;
        // The emulator encodes keys into one handle; the session keeps another for
        // pasted text, which is written as it is.
        let input = writer.clone();
        let emulator = Emulator::with_writer(geometry, policy, Box::new(writer));
        let reader = pty
            .take_reader()
            .ok_or_else(|| "the pty gave no reader".to_string())?;
        let raw_fd = pty.raw_fd();
        let (sender, chunks) = mpsc::sync_channel(QUEUE_CHUNKS);
        let handle = thread::Builder::new()
            .name("pty-reader".to_string())
            .spawn(move || read_loop(reader, sender, wake, raw_fd))
            .map_err(|err| format!("cannot start the reader thread: {err}"))?;
        Ok(Self {
            emulator,
            pty,
            input,
            chunks,
            reader: Some(handle),
            geometry,
            cell,
            exit_code: None,
        })
    }

    /// Lines kept above the visible rows, capped by the emulator policy.
    pub fn scrollback_rows(&self) -> usize {
        self.emulator.scrollback_rows()
    }

    /// The text of every line kept, oldest first, for the session file.
    pub fn history_lines(&self) -> Vec<String> {
        self.emulator.history_lines()
    }

    /// Puts saved history above the new child's first output.
    pub fn restore_history(&mut self, lines: &[String]) {
        self.emulator.restore_history(lines);
    }

    /// Feeds everything the child has written since the last call. Returns true when
    /// the screen may have changed, or when the child has ended.
    ///
    /// The exit code is checked on every call, not only when output arrived: a child
    /// that exits without printing must still be seen, or its pane would sit there.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        loop {
            match self.chunks.try_recv() {
                Ok(chunk) => {
                    self.emulator.feed(&chunk);
                    changed = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        if self.exit_code.is_none() {
            self.exit_code = self.pty.try_wait().ok().flatten();
            changed |= self.exit_code.is_some();
        }
        changed
    }

    /// Writes words into the screen as if the child had printed them. A pane whose
    /// session is gone has no child left to print them, so the shell says them itself.
    pub fn say(&mut self, text: &str) {
        self.emulator
            .feed(format!("\u{1b}[0m\r\n{text}\r\n").as_bytes());
    }

    /// The physical line number of the top visible row.
    pub fn visible_first_line(&self) -> usize {
        self.emulator.visible_first_line()
    }

    /// How far above the newest line the view sits, in rows: 0 is the newest line.
    pub fn scroll_rows(&self) -> usize {
        self.emulator.scroll_rows()
    }

    /// Scrolls the view of the screen by `rows`: positive goes back into the scrollback.
    pub fn scroll_by(&mut self, rows: isize) {
        self.emulator.scroll_by(rows);
    }

    /// Puts the view back on the newest line.
    pub fn scroll_to_bottom(&mut self) {
        self.emulator.scroll_to_bottom();
    }

    /// Encodes one key press and sends it to the child.
    pub fn key(&mut self, key: Key, mods: Mods) -> Result<(), String> {
        self.emulator.key_down(key, mods)
    }

    /// Writes text to the child without key encoding. Used for paste.
    ///
    /// A program that asked for a bracketed paste (DECSET 2004) gets the markers around
    /// the text, so it can tell the paste from typing. Everything else gets the text as
    /// it is.
    pub fn paste(&mut self, text: &str) -> Result<(), String> {
        let wrapped;
        let bytes = if self.emulator.bracketed_paste() {
            wrapped = format!("\u{1b}[200~{text}\u{1b}[201~");
            wrapped.as_bytes()
        } else {
            text.as_bytes()
        };
        self.input
            .write_all(bytes)
            .and_then(|()| self.input.flush())
            .map_err(|err| format!("cannot write to the pty: {err}"))
    }

    /// The directory the child is working in, when the system says: on Linux, the link
    /// the kernel keeps for the process. `None` on a system that keeps no such link.
    pub fn cwd(&self) -> Option<std::path::PathBuf> {
        let pid = self.pty.pid()?;
        std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
    }

    /// Sets the grid size for both the emulator and the pty.
    pub fn resize(&mut self, geometry: Geometry) -> Result<(), String> {
        if geometry.cols == self.geometry.cols && geometry.rows == self.geometry.rows {
            return Ok(());
        }
        self.geometry = geometry;
        self.emulator.resize(geometry);
        self.pty
            .resize(geometry.cols as u16, geometry.rows as u16, self.cell)
    }

    pub fn geometry(&self) -> Geometry {
        self.geometry
    }

    /// Takes the colours of `theme`; the pty and the screen are untouched.
    pub fn set_theme(&mut self, theme: &Theme) {
        self.emulator.set_theme(theme);
    }

    pub fn cells(&self) -> Vec<Vec<crate::emulator::Cell>> {
        self.emulator.visible_cells()
    }

    /// Fills `out` with the visible cells, reusing its row buffers.
    pub fn fill_cells(&self, out: &mut Vec<Vec<crate::emulator::Cell>>) {
        self.emulator.fill_visible_cells(out);
    }

    /// The visible screen as plain text, one line per row. Used to recognise a message
    /// the child printed, such as an ssh host key refusal.
    pub fn text(&self) -> String {
        self.emulator.visible_lines().join("\n")
    }

    /// What the program last said about its progress, if anything.
    pub fn progress(&self) -> crate::emulator::Progress {
        self.emulator.progress()
    }

    pub fn cursor_cell(&self) -> Option<(usize, usize)> {
        self.emulator.cursor_cell()
    }

    /// The link on the visible cell at `row` and `col`: an OSC 8 hyperlink when the
    /// program set one, else an HTTP or HTTPS URL in the row's text.
    pub fn link_at(&self, row: usize, col: usize) -> Option<String> {
        if let Some(url) = self.emulator.hyperlink_at(row, col) {
            return Some(url);
        }
        let text = self.emulator.visible_row_text(row)?;
        crate::links::at(&text, col)
    }

    /// The child's exit code, once it has ended.
    pub fn exit_code(&mut self) -> Option<u32> {
        if self.exit_code.is_none() {
            self.exit_code = self.pty.try_wait().ok().flatten();
        }
        self.exit_code
    }

    /// Ends the child and waits for the reader thread to finish.
    pub fn close(&mut self) {
        self.pty.kill();
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(unix)]
fn wait_readable(fd: i32) -> bool {
    loop {
        let mut poll_fd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut poll_fd, 1, -1) };
        if ready < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return false;
        }
        return ready > 0;
    }
}

fn read_loop(
    mut reader: Box<dyn Read + Send>,
    sender: SyncSender<Vec<u8>>,
    wake: impl Fn(),
    fd: Option<i32>,
) {
    #[cfg(not(unix))]
    let _ = fd;
    let mut buffer = vec![0u8; CHUNK_BYTES];
    loop {
        #[cfg(unix)]
        if let Some(fd) = fd {
            if !wait_readable(fd) {
                break;
            }
        }
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                if sender.send(buffer[..read].to_vec()).is_err() {
                    break;
                }
                wake();
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(_) => break,
        }
    }
    // Wake once more when the child is gone, so the loop can see the exit code even
    // when the last read produced no output.
    wake();
}
