# Battery Monitor

A small always-on-top overlay and tray icon that shows the battery level of your game controllers.
It works on Linux and Windows and is written in Rust.

- **Supported controllers:** PS5 DualSense and DualSense Edge, PS4 DualShock 4, and Xbox controllers.
  On Linux it also shows any other gamepad whose kernel driver reports a battery, such as the Switch Pro controller or Joy-Cons.
- **Overlay:** transparent and click-through. You can drag it anywhere, and it grows away from the nearest screen edge.
- **Indicators:** a battery icon and/or percentage, a charging bolt, and colors by level. With several pads it labels them P1, P2… or by model.
- **Low-battery alerts:** the overlay blinks and you get a desktop notification. A reminder repeats every 5 minutes.
- **Auto-hide:** the window is unmapped when no controller is connected, so it doesn't interfere with fullscreen games.
- **Start with the system:** a toggle in Settings.
- **Light on resources:** it does nothing between polls (every 5 s by default) and only repaints when something changes.

## Install

You need a [Rust toolchain](https://rustup.rs).

```bash
cargo install --path .        # installs ~/.cargo/bin/battery-monitor
battery-monitor
```

Or use the build script on Linux:

```bash
./build.sh                    # release build: target/release/battery-monitor
./build.sh -c -i -r           # check + install to ~/.local/bin (with menu entry) + restart it
./build.sh -w                 # also cross-build the Windows .exe (needs: sudo apt install mingw-w64)
```

On Windows, `cargo build --release` produces `target\release\battery-monitor.exe`.
The binary is self-contained: copy it anywhere.

### Linux notes

- The tray icon uses StatusNotifierItem. Cinnamon, KDE, XFCE and most panels support it.
  GNOME needs the *AppIndicator* extension.
  If there is no tray, the settings window opens at startup instead.
- **Xbox over Bluetooth:** the stock kernel driver does not report the battery. Install [xpadneo](https://github.com/atar-axis/xpadneo) to get it.
  Over USB, Xbox pads are on the cable, so there is no battery to show.
- The overlay needs X11. In a Wayland session it runs through XWayland, where it can place itself and stay on top.
  Set `BATTERY_MONITOR_WAYLAND=1` to force the native Wayland backend (position and always-on-top are then up to the compositor).
- No udev rules are needed: batteries are read from `/sys/class/power_supply`.

### Windows notes

- PlayStation pads are read over HID and Xbox pads through XInput.
- XInput only reports four coarse levels, shown as `~25%`, `~60%`, etc. Wired XInput devices are skipped (see [xinput.rs](src/devices/xinput.rs)).
- Exclusive-fullscreen games draw over every window. Use borderless/windowed fullscreen to see the overlay.

## Usage

Right-click the tray icon for *Show overlay*, *Settings…*, *Move overlay*, *Refresh now* and *Quit*.
Left-click it to open the settings.

To move the overlay, choose *Move overlay*, drag it, then double-click or right-click it to save.
You can drag it to any monitor. It remembers the monitor by name and falls back to the primary monitor when that one is unplugged.

Settings are saved to `~/.config/battery-monitor/config.toml` on Linux, or `%APPDATA%\battery-monitor\config\config.toml` on Windows.

The command line is useful for checking what is detected:

```bash
battery-monitor --list              # print connected controllers and exit
battery-monitor --watch             # keep printing every poll interval
battery-monitor --list -b hid       # use only one backend
RUST_LOG=debug battery-monitor      # diagnostics
```

## How it works

```
src/
  main.rs            CLI and startup
  app.rs             overlay window, edit mode, wiring
  overlay.rs         overlay drawing (battery glyph, colors)
  settings.rs        settings window
  alerts.rs          low-battery blink/notification logic
  config.rs          TOML settings
  model.rs           Controller / Family / Charge / Connection
  monitors.rs        monitor layout and global pointer (RandR / Win32)
  tray/              tray icon (ksni on Linux, tray-icon on Windows)
  devices/
    mod.rs           Backend trait, Scanner (dedupe), Monitor thread
    catalog.rs       known controllers by USB vendor/product id
    sysfs.rs         Linux: kernel power_supply batteries
    xinput.rs        Windows: XInput
    hid/             raw HID reports (DualSense, DualShock 4)
```

A **backend** is one way of asking the OS about controllers.
The scanner runs the enabled backends in priority order. It drops any controller that an earlier backend already reported, matching them by Bluetooth MAC or serial number.

| Backend  | Platform | Default | Notes |
|----------|----------|---------|-------|
| `sysfs`  | Linux    | yes     | Uses the batteries the kernel drivers already decode. Needs no permissions. |
| `hid`    | both     | Windows | Parses input reports. On Linux it needs read access to `/dev/hidraw*`. |
| `xinput` | Windows  | yes     | Xbox and other XInput pads. |

## Adding a controller

1. **The OS already reports its battery.** This is the case for any Linux driver that creates a `power_supply`, and for XInput on Windows.
   Add a line to [`catalog.rs`](src/devices/catalog.rs) so it gets a proper name and label.
   On Linux an unknown pad still shows up as long as it has a joystick device.
2. **The battery must be read from raw HID reports.**
   1. Add a module in [`devices/hid/`](src/devices/hid/) that implements `HidDriver`.
      It needs `matches(vid, pid)`, `parse(report)`, and optionally `enable_full_reports`.
   2. Register the module in `DRIVERS` and add its vendor to `VENDORS`.
   3. Keep `parse` a pure function over the report bytes and unit-test it with captured reports, like [`dualsense.rs`](src/devices/hid/dualsense.rs).
3. **The controller needs a whole new API** (for example Bluetooth LE GATT). Implement the `Backend` trait and register it in `devices/mod.rs`.

Run `cargo test` for the report parsers and logic, and `battery-monitor --list -b <backend>` to try a backend on real hardware.

## License

MIT
