//! `glowbar app`: the application window. It is a program of its own that lasts as long as
//! the window does, so nothing of it is kept in memory while the window is closed. Like the
//! tray menu it only saves settings: the background service sees the file change and sends
//! them. Opening the window starts the service if it isn't running, closing the window
//! leaves it running, and Quit Glowbar stops both.
//!
//! winit opens the window, on X11 or Wayland; egui lays it out; [`raster`] draws it, and
//! softbuffer puts the pixels on the window. It is drawn again only when something happens.

use std::io::{self, IsTerminal};
use std::num::NonZeroU32;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use egui::{Key, Modifiers, ViewportBuilder, ViewportId};
use egui_winit::accesskit_winit;
use glowbar::lock::{Holder, InstanceLock};
use glowbar::protocol::{Effect, LightingSettings};
use glowbar::raster::{self, Canvas, Textures};
use glowbar::watch::{Event, Watcher};
use glowbar::window::{self, Panel, Request};
use glowbar::{icon, look, settings};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

use crate::service::{self, SERVICE_LOCK};

const WINDOW_LOCK: &str = "glowbar-window.lock";
/// What the window starts when nothing is sending the settings.
const SERVICE: &str = if cfg!(feature = "tray") { "tray" } else { "daemon" };
/// A color being dragged changes on every frame. The file is saved, and so the monitor sent
/// to, this often at most.
const SAVE_EVERY: Duration = Duration::from_millis(100);
/// How long a service just started has to show up before the window says it isn't running.
const SERVICE_START: Duration = Duration::from_secs(3);

/// Starts another copy of this program on its own, so it outlasts this one and a terminal
/// this one was started from.
fn start(command: &str) -> io::Result<()> {
    let mut program = Command::new(env::current_exe()?);
    program.arg(command).stdin(Stdio::null()).process_group(0);
    if io::stderr().is_terminal() {
        // It may outlast the terminal, and writing to one that's gone is an error.
        program.stdout(Stdio::null()).stderr(Stdio::null());
    }
    let mut child = program.spawn()?;
    // Someone has to collect it if it ends first, or it stays in the process table.
    thread::spawn(move || child.wait());
    Ok(())
}

fn holder(lock: &str) -> Option<Holder> {
    InstanceLock::holder(&service::lock_path(lock)?).ok().flatten()
}

/// Asks whoever holds `lock` to end.
fn stop(lock: &str) {
    let process = holder(lock).and_then(|holder| libc::pid_t::try_from(holder.process_id).ok());
    // Zero and negative numbers would mean whole groups of processes, never one holder.
    if let Some(process) = process.filter(|&process| process > 0) {
        // SAFETY: kill takes a process ID and a signal number, no pointers.
        unsafe { libc::kill(process, libc::SIGTERM) };
    }
}

/// Opens the window, as the tray icon does when asked.
#[cfg_attr(not(feature = "tray"), allow(dead_code))]
pub fn open() -> io::Result<()> {
    start("app")
}

/// Closes the window if one is open.
#[cfg_attr(not(feature = "tray"), allow(dead_code))]
pub fn close() {
    stop(WINDOW_LOCK);
}

/// Makes this process the one window. A window that's already open is closed first: a new
/// window comes up in front on every desktop, while on Wayland nothing lets a program raise
/// one it already has.
fn become_the_window() -> Result<Option<InstanceLock>, String> {
    let Some(path) = service::lock_path(WINDOW_LOCK) else { return Ok(None) };
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match InstanceLock::acquire(&path) {
            Ok(Some(lock)) => return Ok(Some(lock)),
            Ok(None) if Instant::now() < deadline => {
                stop(WINDOW_LOCK);
                thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => return Err("A Glowbar window is already open and didn't close to make way for this one.".to_owned()),
            Err(error) => return Err(format!("Could not lock {}: {error}", path.display())),
        }
    }
}

/// Watches for what the window shows changing under it, and wakes the window when it does.
fn watch(settings: &Path, window: egui::Context) -> io::Result<Receiver<Event>> {
    let mut watcher = Watcher::new(Path::new("/dev"))?;
    watcher.watch_settings(settings)?;
    if let Some(lock) = service::lock_path(SERVICE_LOCK) {
        watcher.watch_service(&lock)?;
    }
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        while let Ok(events) = watcher.wait(None) {
            if events.is_empty() {
                continue;
            }
            for event in events {
                if sender.send(event).is_err() {
                    return;
                }
            }
            window.request_repaint();
        }
    });
    Ok(receiver)
}

struct Window {
    panel: Panel,
    path: PathBuf,
    events: Receiver<Event>,
    /// Whether the panel's settings have changed since they were last saved.
    unsaved: bool,
    last_save: Option<Instant>,
    /// Why the settings file couldn't be read or saved, the last time it was tried.
    file_problem: Option<String>,
    /// Why this window can't do part of its job, for as long as it's open.
    own_problem: Option<String>,
    /// When a service this window started should have shown up by.
    service_due: Option<Instant>,
    _lock: Option<InstanceLock>,
}

impl Window {
    fn new(path: PathBuf, lock: Option<InstanceLock>, window: &egui::Context) -> Window {
        let (saved, file_problem) = match service::saved_settings(&path) {
            Ok(saved) => (saved, None),
            Err(unreadable) => (None, Some(unreadable)),
        };
        let mut own_problem = None;
        let watching = path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| watch(&path, window.clone()));
        let events = watching.unwrap_or_else(|error| {
            own_problem = Some(format!("Could not watch for changes, so this window may show old news: {error}"));
            mpsc::channel().1
        });

        let mut service_due = None;
        if service::lock_path(SERVICE_LOCK).is_none() {
            own_problem.get_or_insert_with(|| {
                "Can't tell whether Glowbar is running in the background, because XDG_RUNTIME_DIR isn't set. \
                 Changes are saved, and sent if it is."
                    .to_owned()
            });
        } else if holder(SERVICE_LOCK).is_none() {
            match start(SERVICE) {
                Ok(()) => service_due = Some(Instant::now() + SERVICE_START),
                Err(error) => {
                    own_problem = Some(format!("Could not start Glowbar in the background, so changes are saved but not sent: {error}"))
                }
            }
        }

        let mut this = Window {
            panel: Panel::new(saved.unwrap_or(LightingSettings::new(Effect::StaticColor))),
            path,
            events,
            unsaved: false,
            last_save: None,
            file_problem,
            own_problem,
            service_due,
            _lock: lock,
        };
        this.look();
        this
    }

    /// Finds out what the first lines of the window should say.
    fn look(&mut self) {
        self.panel.monitor_connected = service::controllers().is_ok_and(|nodes| !nodes.is_empty());
        let waiting = self.service_due.is_some_and(|due| Instant::now() < due);
        self.panel.problem = self.file_problem.clone().or_else(|| self.own_problem.clone()).or_else(|| match holder(SERVICE_LOCK) {
            // The service's own account of why the settings aren't reaching the light bar.
            Some(service) => Some(service.note).filter(|note| !note.is_empty()),
            None if waiting => None,
            None => Some(
                "Glowbar isn't running in the background, so changes are saved but not sent. Open this window again to start it."
                    .to_owned(),
            ),
        });
    }

    fn save(&mut self) {
        self.file_problem = settings::save(&self.path, &self.panel.settings)
            .err()
            .map(|error| format!("Could not save the settings to {}: {error}", self.path.display()));
        self.unsaved = false;
        self.last_save = Some(Instant::now());
        self.look();
    }

    /// When a change that's waiting should be saved: now, or a moment after the save
    /// before it.
    fn save_due(&self) -> Option<Instant> {
        self.unsaved.then(|| self.last_save.map_or_else(Instant::now, |at| at + SAVE_EVERY))
    }

    /// Saves a waiting change whose time has come. Returns whether it did.
    fn save_when_due(&mut self) -> bool {
        let due = self.save_due().is_some_and(|at| at <= Instant::now());
        if due {
            self.save();
        }
        due
    }

    /// When something is next due with nothing happening in the window: `keep_time` is to
    /// be called then.
    fn due(&self) -> Option<Instant> {
        self.save_due().into_iter().chain(self.service_due).min()
    }

    /// Does what has come due. Returns whether the window has something new to show.
    fn keep_time(&mut self) -> bool {
        let saved = self.save_when_due();
        let waited = self.service_due.is_some_and(|due| due <= Instant::now());
        if waited {
            // Long enough for a service to show up: look again, and say so if none has.
            self.service_due = None;
            self.look();
        }
        saved || waited
    }
}

impl Window {
    /// Takes in what changed under the window since it was last drawn.
    fn catch_up(&mut self) {
        let (mut saved_elsewhere, mut look) = (false, false);
        for event in self.events.try_iter() {
            match event {
                Event::SettingsChanged => saved_elsewhere = true,
                Event::Node(_) | Event::ServiceChanged => look = true,
                Event::HomeAssistantChanged => {}
            }
        }
        // A change waiting here to be saved is newer than whatever is in the file.
        if saved_elsewhere && !self.unsaved {
            match service::saved_settings(&self.path) {
                Ok(Some(saved)) => (self.panel.settings, self.file_problem) = (saved, None),
                Ok(None) => {}
                Err(unreadable) => self.file_problem = Some(unreadable),
            }
            look = true;
        }
        if look {
            self.look();
        }
    }

    /// Draws the window's contents and does what was asked in them. Returns whether the
    /// window should close.
    fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut quit = ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Q));
        let close = ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::W));
        match self.panel.ui(ui) {
            // Saving the same settings again is a change to the file, which the service sends.
            Some(Request::Changed | Request::SendAgain) => {
                self.unsaved = true;
                self.save_when_due();
            }
            Some(Request::Quit) => quit = true,
            None => {}
        }
        if quit {
            self.finish();
            stop(SERVICE_LOCK);
        }
        quit || close
    }

    /// Saves what the window was still holding on to. Called before it closes.
    fn finish(&mut self) {
        if self.unsaved {
            self.save();
        }
    }
}

/// The tray icon's lit light bar, for the window's title bar and the taskbar.
fn window_icon() -> egui::IconData {
    let pixmap = icon::pixmaps(true).pop().expect("the icon comes in several sizes");
    let rgba = pixmap.argb.as_chunks::<4>().0.iter().flat_map(|&[alpha, red, green, blue]| [red, green, blue, alpha]).collect();
    egui::IconData { rgba, width: pixmap.size as u32, height: pixmap.size as u32 }
}

/// What wakes the window's event loop from outside it.
enum Wake {
    /// The window should be drawn again, at this time.
    Draw(Instant),
    /// Assistive technology, such as a screen reader, wants something of the window.
    Accessibility(accesskit_winit::Event),
}

impl From<accesskit_winit::Event> for Wake {
    fn from(event: accesskit_winit::Event) -> Wake {
        Wake::Accessibility(event)
    }
}

/// The window once it's open.
struct Open {
    window: Arc<winit::window::Window>,
    input: egui_winit::State,
    surface: softbuffer::Surface<Arc<winit::window::Window>, Arc<winit::window::Window>>,
    textures: Textures,
    contents: Window,
}

/// The program around the window: opens it when the desktop is ready for one, hands it what
/// happens, and draws it when it has changed.
struct Program {
    egui: egui::Context,
    wake: EventLoopProxy<Wake>,
    /// What to make the window with; taken when it opens.
    start: Option<(PathBuf, Option<InstanceLock>)>,
    open: Option<Open>,
    draw_at: Option<Instant>,
    /// Why the window couldn't open or be drawn, which ends the program.
    failure: Option<String>,
}

impl Program {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Open, String> {
        let (path, lock) = self.start.take().ok_or("The window was already opened.")?;
        let builder = ViewportBuilder::default()
            .with_title("Glowbar")
            // What a Wayland desktop matches to glowbar.desktop, for the window's name and
            // icon, and the window class on X11.
            .with_app_id("glowbar")
            .with_icon(window_icon())
            // As big as what it shows, and kept so.
            .with_inner_size(window::size())
            .with_resizable(false)
            // Shown once assistive technology has been told about it, which has to come first.
            .with_visible(false);
        let window = egui_winit::create_window(&self.egui, event_loop, &builder).map_err(|error| error.to_string())?;
        let window = Arc::new(window);
        let mut input =
            egui_winit::State::new(self.egui.clone(), ViewportId::ROOT, &window, Some(window.scale_factor() as f32), window.theme(), None);
        input.init_accesskit(event_loop, &window, self.wake.clone());
        let surface = softbuffer::Context::new(window.clone())
            .and_then(|context| softbuffer::Surface::new(&context, window.clone()))
            .map_err(|error| error.to_string())?;
        window.set_visible(true);
        let contents = Window::new(path, lock, &self.egui);
        Ok(Open { window, input, surface, textures: Textures::default(), contents })
    }

    /// Lays the window out and draws it. Returns whether it should close.
    fn draw(&mut self) -> Result<bool, String> {
        let Some(open) = &mut self.open else { return Ok(false) };
        let size = open.window.inner_size();
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return Ok(false) };

        open.contents.catch_up();
        let input = open.input.take_egui_input(&open.window);
        let mut close = false;
        let mut output = self.egui.run_ui(input, |ui| close |= open.contents.ui(ui));
        open.input.handle_platform_output(&open.window, output.platform_output);
        open.textures.update(&mut output.textures_delta);
        let primitives = self.egui.tessellate(output.shapes, output.pixels_per_point);

        let drawing = |error: softbuffer::SoftBufferError| format!("Could not draw the Glowbar window: {error}");
        open.surface.resize(width, height).map_err(drawing)?;
        let mut pixels = open.surface.buffer_mut().map_err(drawing)?;
        let mut canvas = Canvas { width: size.width as usize, height: size.height as usize, pixels: &mut pixels };
        raster::paint(&mut canvas, self.egui.global_style().visuals.panel_fill, &primitives, &open.textures, output.pixels_per_point);
        pixels.present().map_err(drawing)?;
        Ok(close)
    }

    fn close(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(open) = &mut self.open {
            open.contents.finish();
        }
        event_loop.exit();
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, failure: String) {
        self.failure = Some(failure);
        self.close(event_loop);
    }
}

impl ApplicationHandler<Wake> for Program {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_none() {
            match self.open(event_loop) {
                Ok(open) => {
                    open.window.request_redraw();
                    self.open = Some(open);
                }
                Err(error) => self.fail(event_loop, format!("Could not open the Glowbar window: {error}")),
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else { return };
        // Being drawn is no reason to be drawn again, though egui-winit counts it as one.
        if open.input.on_window_event(&open.window, &event).repaint && event != WindowEvent::RedrawRequested {
            open.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => self.close(event_loop),
            WindowEvent::RedrawRequested => match self.draw() {
                Ok(true) => self.close(event_loop),
                Ok(false) => {}
                Err(error) => self.fail(event_loop, error),
            },
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, wake: Wake) {
        let Some(open) = &mut self.open else { return };
        match wake {
            Wake::Draw(at) => self.draw_at = Some(self.draw_at.map_or(at, |already| already.min(at))),
            Wake::Accessibility(event) => {
                match event.window_event {
                    accesskit_winit::WindowEvent::InitialTreeRequested => self.egui.enable_accesskit(),
                    accesskit_winit::WindowEvent::ActionRequested(request) => open.input.on_accesskit_action_request(request),
                    accesskit_winit::WindowEvent::AccessibilityDeactivated => self.egui.disable_accesskit(),
                }
                open.window.request_redraw();
            }
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: StartCause) {}

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let mut draw = self.draw_at.is_some_and(|at| at <= Instant::now());
        if draw {
            self.draw_at = None;
        }
        let mut due = None;
        if let Some(open) = &mut self.open {
            // What the window is waiting to do, such as saving a change it held back, is
            // done here when its time comes, whatever is or isn't drawn by then.
            draw |= open.contents.keep_time();
            due = open.contents.due();
            if draw {
                open.window.request_redraw();
            }
        }
        // Nothing is drawn, and nothing runs, until something happens or a time set for it
        // comes.
        let next = self.draw_at.into_iter().chain(due).min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// Shows the window and returns when it's closed.
pub fn run() -> Result<(), String> {
    let lock = become_the_window()?;
    let path = service::settings_path()?;
    let opening = |error: winit::error::EventLoopError| format!("Could not open the Glowbar window: {error}");
    let event_loop = EventLoop::<Wake>::with_user_event().build().map_err(opening)?;
    let wake = event_loop.create_proxy();
    let egui = egui::Context::default();
    // Before the first picture, which would otherwise be in egui's own typeface.
    look::apply(&egui);
    let waker = wake.clone();
    egui.set_request_repaint_callback(move |request| {
        // The loop being gone means the window is closing: nothing left to draw.
        let _ = waker.send_event(Wake::Draw(Instant::now() + request.delay));
    });
    let mut program = Program { egui, wake, start: Some((path, lock)), open: None, draw_at: None, failure: None };
    event_loop.run_app(&mut program).map_err(opening)?;
    program.failure.map_or(Ok(()), Err)
}
