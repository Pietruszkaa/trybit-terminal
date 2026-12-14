//! Phase 3 spike: one window, a grid from the adapter (80x24 unless `--grid` says
//! otherwise), and timings.
//!
//! It renders a fixed number of frames, prints the numbers, and closes itself.
//! Numbers it prints:
//! - frame interval: time between one present and the next, which is the display rate when vsync holds;
//! - cpu: build the instance list and submit it, no waiting;
//! - present: `frame.present()`, which waits for the display;
//! - input to present: a synthetic key feed to the frame that shows it. It skips the
//!   operating system input path and the compositor, so it is a lower bound of what a
//!   real key press costs.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use trybit_terminal::emulator::{Cell, Emulator, Geometry, Policy};
use trybit_terminal::render::offscreen::{write_png, Offscreen};
use trybit_terminal::render::Renderer;

const FIXTURES: [&str; 3] = [
    "tests/fixtures/01-plain-text.vt",
    "tests/fixtures/02-sgr-colour.vt",
    "tests/fixtures/07-attributes.vt",
];

fn fixture_emulator(cols: usize, rows: usize) -> Emulator {
    let mut emulator = Emulator::new(Geometry::cells(rows, cols), Policy::default());
    for path in FIXTURES {
        match fs::read(path) {
            Ok(bytes) => emulator.feed(&bytes),
            Err(err) => eprintln!("{path}: {err}"),
        }
    }
    emulator
}

struct Spike {
    emulator: Emulator,
    lines: Vec<Vec<Cell>>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    cols: usize,
    rows: usize,
    frames: usize,
    limit: usize,
    frame_ms: Vec<f64>,
    cpu_ms: Vec<f64>,
    present_ms: Vec<f64>,
    input_ms: Vec<f64>,
    last_present: Option<Instant>,
    input_at: Option<Instant>,
    reported: bool,
    backends: wgpu::Backends,
}

impl Spike {
    fn new(limit: usize, backends: wgpu::Backends, cols: usize, rows: usize) -> Self {
        let mut emulator = Emulator::new(Geometry::cells(rows, cols), Policy::default());
        for path in FIXTURES {
            match fs::read(path) {
                Ok(bytes) => emulator.feed(&bytes),
                Err(err) => eprintln!("{path}: {err}"),
            }
        }
        let lines = emulator.visible_cells();
        Self {
            emulator,
            lines,
            window: None,
            renderer: None,
            cols,
            rows,
            frames: 0,
            limit,
            frame_ms: Vec::new(),
            cpu_ms: Vec::new(),
            present_ms: Vec::new(),
            input_ms: Vec::new(),
            last_present: None,
            input_at: None,
            reported: false,
            backends,
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(mut renderer) = self.renderer.take() else {
            return;
        };

        // Synthetic input: one feed every 20 frames, timed to the present that shows it.
        if self.frames.is_multiple_of(20) {
            self.emulator.feed(b"tick ");
            self.lines = self.emulator.visible_cells();
            self.input_at = Some(Instant::now());
        }

        let timing = renderer.render(&self.lines);
        self.renderer = Some(renderer);

        let now = Instant::now();
        match timing {
            Ok(timing) => {
                self.cpu_ms.push(timing.cpu_ms);
                self.present_ms.push(timing.present_ms);
            }
            Err(message) => {
                eprintln!("frame {0}: {message}", self.frames);
                event_loop.exit();
                return;
            }
        }
        if let Some(last) = self.last_present {
            self.frame_ms.push((now - last).as_secs_f64() * 1000.0);
        }
        self.last_present = Some(now);
        if let Some(start) = self.input_at.take() {
            self.input_ms.push((now - start).as_secs_f64() * 1000.0);
        }

        self.frames += 1;
        if self.frames >= self.limit && !self.reported {
            self.reported = true;
            self.report();
            // Drop the surface before the window, so the graphics stack tears down
            // in order. Without this the process segfaults after the last frame.
            self.renderer = None;
            self.window = None;
            event_loop.exit();
        }
    }

    fn report(&self) {
        let (cell_w, cell_h) = self
            .renderer
            .as_ref()
            .map(|renderer| renderer.cell_size())
            .unwrap_or((0, 0));
        println!(
            "adapter {}",
            self.renderer
                .as_ref()
                .map(|r| r.adapter_name())
                .unwrap_or("?")
        );
        println!(
            "font {} at 15 px, cell {cell_w}x{cell_h} px",
            self.renderer.as_ref().map(|r| r.font_name()).unwrap_or("?")
        );
        let (surface_w, surface_h) = self.renderer.as_ref().map(|r| r.size()).unwrap_or((0, 0));
        println!(
            "grid {}x{}, window {}x{} px, surface {surface_w}x{surface_h} px",
            self.cols,
            self.rows,
            self.cols as u32 * cell_w,
            self.rows as u32 * cell_h
        );
        println!(
            "quads {}",
            self.renderer.as_ref().map(|r| r.last_quads()).unwrap_or(0)
        );
        println!("frames {}", self.frames);
        println!("frame_interval_ms {}", stats(&self.frame_ms));
        println!("cpu_ms {}", stats(&self.cpu_ms));
        println!("present_ms {}", stats(&self.present_ms));
        println!("input_to_present_ms {}", stats(&self.input_ms));
    }
}

fn stats(values: &[f64]) -> String {
    if values.is_empty() {
        return "not measured".to_string();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p50 = percentile(&sorted, 50.0);
    let p95 = percentile(&sorted, 95.0);
    format!(
        "n={} p50={p50:.2} p95={p95:.2} max={:.2}",
        sorted.len(),
        sorted[sorted.len() - 1]
    )
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let index = ((sorted.len() as f64 - 1.0) * p / 100.0).round() as usize;
    sorted[index.min(sorted.len() - 1)]
}

impl ApplicationHandler for Spike {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // The window has to hold the whole grid, or the numbers describe a picture
        // smaller than the grid the CPU built quads for.
        let attributes = Window::default_attributes()
            .with_title("TryBit Terminal, renderer spike")
            .with_inner_size(winit::dpi::LogicalSize::new(960, 640));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                eprintln!("cannot create a window: {err}");
                event_loop.exit();
                return;
            }
        };
        let background = self.emulator.default_colours().1;
        match Renderer::new(
            window.clone(),
            self.backends,
            background,
            15.0,
            &trybit_terminal::font::Fonts::default(),
        ) {
            Ok(renderer) => {
                let (cell_w, cell_h) = renderer.cell_size();
                let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(
                    self.cols as u32 * cell_w,
                    self.rows as u32 * cell_h,
                ));
                self.renderer = Some(renderer);
            }
            Err(message) => {
                eprintln!("{message}");
                event_loop.exit();
                return;
            }
        }
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::RedrawRequested => self.draw(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

/// Renders one frame with no window, reads it back and writes a PNG.
fn render_png(path: &Path, cols: u32, rows: u32) -> Result<(), String> {
    let emulator = fixture_emulator(cols as usize, rows as usize);
    let background = emulator.default_colours().1;
    let mut offscreen = Offscreen::new_grid(cols, rows, background)?;
    let (width, height) = offscreen.size();
    let pixels = offscreen.render(&emulator.visible_cells())?;
    write_png(path, width, height, &pixels)?;
    println!(
        "wrote {}: {}x{} px, cell {:?}, font {}, {} quads",
        path.display(),
        width,
        height,
        offscreen.cell_size(),
        offscreen.font_name(),
        offscreen.quads()
    );
    Ok(())
}

/// `300x100` as `(300, 100)`: columns, then rows.
fn parse_grid(value: &str) -> Option<(usize, usize)> {
    let (cols, rows) = value.split_once('x')?;
    let cols = cols.trim().parse().ok()?;
    let rows = rows.trim().parse().ok()?;
    if cols == 0 || rows == 0 {
        return None;
    }
    Some((cols, rows))
}

fn main() {
    let mut limit = 300;
    let mut backends = wgpu::Backends::all();
    let mut cols = 80;
    let mut rows = 24;
    let mut png: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--png" => png = args.next(),
            "--frames" => {
                if let Some(value) = args.next() {
                    limit = value.parse().unwrap_or(300);
                }
            }
            "--grid" => match args.next().as_deref().and_then(parse_grid) {
                Some((c, r)) => {
                    cols = c;
                    rows = r;
                }
                None => eprintln!("--grid wants COLSxROWS, for example 300x100"),
            },
            "--backend" => match args.next().as_deref() {
                Some("vulkan") => backends = wgpu::Backends::VULKAN,
                Some("gl") => backends = wgpu::Backends::GL,
                Some("auto") | None => backends = wgpu::Backends::all(),
                Some(other) => eprintln!("unknown backend: {other}"),
            },
            other => eprintln!("unknown argument: {other}"),
        }
    }

    if let Some(path) = png {
        if let Err(message) = render_png(Path::new(&path), cols as u32, rows as u32) {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return;
    }

    let event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(err) => {
            eprintln!("cannot start the event loop: {err}");
            std::process::exit(1);
        }
    };
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut spike = Spike::new(limit, backends, cols, rows);
    if let Err(err) = event_loop.run_app(&mut spike) {
        eprintln!("event loop failed: {err}");
        std::process::exit(1);
    }
    if !spike.reported {
        spike.report();
    }
}
