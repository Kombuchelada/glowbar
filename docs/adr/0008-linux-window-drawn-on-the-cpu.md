# The Linux window is a program of its own, drawn on the CPU

`glowbar app` opens Glowbar's window on Linux. It is a separate process that lasts as long as
the window, laid out by egui and drawn by a small rasteriser of our own, with no graphics
driver and no desktop toolkit in it.

## Context

The tray menu ([0007](0007-linux-tool-in-rust.md)) covers the settings, but a menu holds no
color picker, GNOME shows no tray without an extension, and a tray icon isn't something one
finds in the applications menu. Glowbar needed a window that can be closed with Glowbar
left running, or closed along with it.

It had to be the same on GNOME, Cinnamon, KDE Plasma and COSMIC, under X11 and Wayland; quick
to open; small in memory; and in Rust like the rest of `linux/`.

Two builds of the same window were measured on the development machine (Linux Mint, an
NVIDIA card, a display at twice normal scale):

| | Window on screen after | Memory while open (RSS) | Idle |
| --- | --- | --- | --- |
| Drawn with OpenGL (eframe's `glow`) on the graphics card | 110 ms | 135 MB | 0% CPU |
| The same, with Mesa drawing OpenGL in software | 50 ms | 118 MB | 0% CPU |
| Drawn on the CPU by `raster.rs` | 25 ms | 21 MB (18 MB at normal scale) | 0% CPU |

The first row is on the real display; the other two are on a virtual display in the sandbox
that `scripts/linux-window-check.sh` uses, the middle one at normal scale. Nearly all of the
OpenGL build's memory was the graphics driver's. The tray process is 9 MB either way.

## Decision

- **The window is its own process.** `glowbar app` starts when the window opens and ends
  when it closes, so the part of Glowbar that runs all day holds none of it.
- **Closing the window leaves Glowbar running; Quit Glowbar stops it.** The service (the
  tray icon or `glowbar daemon`) is a different process and doesn't notice the window going.
  The Quit Glowbar button, and Ctrl+Q, also end the service. The tray menu's Quit closes the
  window too.
- **Opening the window starts the service** when none is running: `glowbar tray`, or
  `glowbar daemon` in a build without the tray.
- **The window only saves settings,** like the tray menu and Home Assistant: saving is
  asking ([0007](0007-linux-tool-in-rust.md)). It watches the settings file, so a change
  made anywhere else shows in it, and never opens the controller.
- **The lock file is how the processes find each other.** Each of the service and the
  window holds a lock in `$XDG_RUNTIME_DIR` with its process ID in it, read only while the
  lock is held. Stopping the other is a `SIGTERM` to that process. The service also leaves
  its latest problem there ("No permission to open /dev/hidraw3…"), which the window shows
  under the status line. The window watches the service's lock file, so nothing polls.
- **Opening the window again replaces it.** A second `glowbar app` ends the first and
  opens a new window. A new window comes up in front on every desktop, whereas Wayland gives
  a program no way to raise a window it already has. The tray icon opens the window on a
  left click and from Open Glowbar in its menu.
- **egui lays the window out, in fonts of its own.** It looks the same on every desktop and
  needs no GTK or Qt. winit opens the window on X11 or Wayland and draws the title bar where
  the desktop leaves that to the window, as GNOME and Cinnamon do on Wayland. AccessKit gives
  screen readers the controls by name.
- **The window is laid out like the Mac panel, and draws its own controls.** The effect
  tiles, the color swatches, the strip of hues and the sliders are painted by `window.rs`
  and tell AccessKit themselves what they are, since egui's own buttons and sliders can't
  be made to look like the panel's. The typeface is Inter and the icons are Lucide's, both
  under licences that allow building them in (SIL Open Font License, ISC). They are cut
  down to the letters and the 19 icons the window shows, 46 KB together, and carry their
  licences in their name tables. The Mac panel's icons are Apple's and can't be shipped.
  Measured as above at normal scale, the window went from 18 MB to 19.5 MB.
- **`raster.rs` draws it,** about 250 lines of safe Rust that fill egui's triangles into
  rows of pixels, and softbuffer puts those on the window. A frame takes 1 to 2.5 ms and is
  drawn only when something happens.
- **The window has one size, measured before it opens.** A window can't be relied on to
  change size once open on Wayland, so the panel takes the same room whatever it shows. A
  problem is spelled out in two lines kept for it, and scrolls there if it's longer.
- **Nothing in the window is told apart by hue alone:** the chosen effect is the one
  filled tile, the chosen color has a ring around it, every color has its name under it,
  and the status dot is filled or hollow. The Mac panel's swatches have no names; these
  keep theirs.
- **Crates:** `egui`, `egui-winit`, `winit` and `softbuffer`, about 140 crates with what
  they bring, behind the `window` feature, on by default. egui 0.38 needs Rust 1.95. The
  release build is optimized as a whole (`lto`), which takes the binary from 27 MB to 16.

## Alternatives rejected

- **GTK 4 or Qt.** Each is at home on one family of desktops and a visitor on the others,
  needs its libraries installed and a C or C++ binding, and GTK 4 draws through the graphics
  card by default too.
- **eframe drawing with OpenGL or wgpu,** the usual way to put egui in a window, and less
  code of our own. It was built first and measured: six times the memory, four times as long
  to appear, and a window that depends on working graphics drivers.
- **The `egui_software_backend` crate,** an existing CPU renderer for egui. Its release is
  for egui 0.34 and is at version 0.0.3.
- **Another Rust toolkit, such as Slint or iced.** Neither was measured. Slint's licences
  (GPL, or a royalty-free one with conditions) don't sit under an MIT project without more
  thought. By the time memory was measured the egui window was built and tested through its
  accessibility tree, and changing only how it's drawn kept all of that.
- **The window inside the tray process,** hidden when closed. The process that runs all day
  would carry the window's memory, and a fault in the window would stop the lighting from
  being restored.
- **Raising the window that's already open.** It works on X11 and not on Wayland, where a
  program needs a token from whatever launched it.
- **A D-Bus interface between the window and the service.** The settings file and the lock
  already say everything the two need to tell each other, in a build without D-Bus too.
- **Letting the window resize to fit a problem line.** It worked on X11. On Wayland winit
  applies the size without telling the application, and the picture stays the old size.

## Consequences

- The rasteriser is ours to keep right. `linux/tests/raster.rs` pins which pixels a shape
  covers, that shapes sharing an edge neither overlap nor leave a gap, blending, textures
  and text. Against the OpenGL build, a screenshot of the whole window matched to within 2%
  on every pixel, apart from one line of text whose color had been changed in between.
- The window is dark, whatever the desktop's theme: winit can't tell which the desktop
  prefers on X11 or on Wayland. It has light colors for when something can.
- A control that is drawn here is ours to keep usable from the keyboard and by a screen
  reader. `linux/tests/window.rs` uses every one through the accessibility tree, and the
  sliders with the pointer too.
- `scripts/linux-window-check.sh` runs the real window in a sandbox, under X11 and as a
  Wayland client of Cinnamon's compositor, and uses it through the accessibility bus. It
  needs more than CI has, so CI's tests cover the panel and the drawing, not the window.
- On Wayland under GNOME and Cinnamon the title bar is winit's, close to the desktop's own
  but not it. Under Cinnamon's compositor it shows a maximize button though the window can't
  be resized. GNOME, KDE Plasma and COSMIC themselves haven't been tried.
- After Quit Glowbar, a service started by systemd stays stopped until the next login or
  `systemctl --user start glowbar`: ending on `SIGTERM` isn't a failure to restart from.
- The window says "Monitor connected" from `/sys`, as `glowbar list` does. Whether the
  settings reached the monitor is the service's to say, in the problem line.
- A service the window started belongs to whatever started the window. Something that ends
  everything it started, as a systemd scope does when it's stopped, ends that service with
  it. The autostart entry and the systemd unit start the service on its own.
