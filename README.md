# Joystick2Mouse

A Windows system-tray application that translates Xbox Adaptive Joystick
(or any XInput-compatible gamepad) input into mouse cursor movement, clicks,
and scrolling. Designed for accessibility — enabling joystick-based mouse
control for users who cannot operate a traditional mouse.

## Features

- **Cursor movement** via analog joystick with power-curve acceleration
- **Time-based acceleration** — cursor speed ramps up the longer you hold the stick
- **Scrolling** via joystick modifier (hold a button + move stick to scroll)
- **Left / Right / Middle click** mapped to configurable buttons
- **Drag toggle** — press a button to start dragging, press again to release
- **Slow & Fast modes** — hold a button to reduce or boost cursor speed
- **Joystick modifiers** — hold a button to change joystick function (e.g., scroll mode)
  - Short press (no joystick movement) still fires the button's action
  - Hold + joystick movement activates modifier mode (action is suppressed)
- **Enable / Disable toggle** — quickly turn mapping on/off without exiting
- **System tray icon** with context menu (Enable/Disable, Settings, Exit)
- **Input capture mode** — press "Assign" then press any key, mouse button, or scroll wheel to map it
- **Hold / Click mode** — per-button choice: hold (down while pressed) or click (one-shot)
- **Keyboard key mapping** — assign any keyboard key to a button
- **Extra mouse buttons** — supports X1 and X2 (back/forward) mouse buttons
- **Settings GUI** — native Win32 dialog with Segoe UI, ComCtl32 v6 visual styles
- **Configurable controller mapping** — map physical buttons (X1–X6) to XInput buttons
- **TOML configuration** — human-readable config file at `%APPDATA%\joystick2mouse\config.toml`
- **Hot-reconnect** — gracefully handles controller disconnect/reconnect

## Xbox Adaptive Joystick

The [Xbox Adaptive Joystick](https://www.xbox.com/en-US/accessories/controllers/xbox-adaptive-joystick)
has the following physical layout:

| Input | Description |
|---|---|
| Joystick | Analog stick (X/Y axes) |
| Stick Press | Joystick click button (870 gf) |
| X1–X4 | Front-face buttons (130 gf each) |
| X5–X6 | Back buttons (130 gf each) |

All buttons are XInput-compatible. The physical-to-XInput mapping can be
configured via the `[controller_mapping]` section in the config file or the
Settings GUI.

## Requirements

- Windows 10 or later
- Rust toolchain (stable, 1.85+)
- Xbox Adaptive Joystick or any XInput-compatible gamepad

## Building

```sh
cargo build --release
```

The binary is output to `target\release\joystick2mouse.exe`.

## Usage

1. Connect your Xbox Adaptive Joystick via USB-C.
2. Run `joystick2mouse.exe`. A system tray icon appears.
3. Move the joystick to control the mouse cursor.
4. Press mapped buttons to click, scroll, drag, etc.
5. Hold a modifier button (e.g., X6) + move joystick to scroll.
6. Right-click the tray icon for options (Enable/Disable, Settings, Exit).

## Default Button Mapping

| Physical Button | XInput | Action | Modifier |
|---|---|---|---|
| Joystick | Left Stick | Cursor movement | — |
| Stick Press | LeftThumb | Left Click | — |
| X1 | A | Left Click | — |
| X2 | B | Right Click | — |
| X3 | X | Middle Click | — |
| X4 | Y | Toggle Drag | — |
| X5 | LB | Slow Mode | — |
| X6 | RB | (None) | Scroll |

All buttons are remappable via the config file or the Settings GUI.

## Configuration

The config file is located at:

```
%APPDATA%\joystick2mouse\config.toml
```

It is auto-created with defaults on first run. See `config.default.toml` in
this repository for the full reference.

### Available Actions

Actions can be assigned via the **Assign** button (input capture) or the **App** dropdown in the Settings GUI.

**Input capture actions** — press Assign, then press a key/mouse/scroll:

| Format | Examples | Description |
|---|---|---|
| `mouse:<button>` | `mouse:left`, `mouse:right`, `mouse:middle`, `mouse:x1`, `mouse:x2` | Mouse button |
| `wheel:<dir>` | `wheel:up`, `wheel:down`, `wheel:left`, `wheel:right` | Scroll wheel |
| `key:<vk_code>` | `key:65` (A), `key:32` (Space), `key:13` (Enter) | Keyboard key |

**App actions** — selected from the dropdown:

| Action | Description |
|---|---|
| `none` | No action |
| `toggle_drag` | Toggle left button hold (drag mode) |
| `slow_mode` | Reduce cursor speed while held |
| `fast_mode` | Boost cursor speed while held |
| `toggle_enabled` | Toggle all joystick-to-mouse mapping |
| `open_settings` | Open the settings GUI window |

### Button Modes

Each button can be set to **Hold** or **Click** mode:

| Mode | Behavior |
|---|---|
| Hold | Input is held while button is pressed, released when button is released |
| Click | Input fires once (down + up) on button press |

### Available Modifier Modes

| Mode | Description |
|---|---|
| `None` | No modifier |
| `Scroll` | Joystick controls scrolling while button is held |

### Cursor Settings

| Key | Default | Description |
|---|---|---|
| `base_speed` | `10.0` | Max pixels per tick at full deflection |
| `exponent` | `2.0` | Acceleration curve (1.0 = linear) |
| `deadzone` | `0.15` | Stick deadzone (0.0–1.0) |
| `poll_interval_ms` | `4` | Polling interval (~250 Hz) |
| `slow_modifier` | `0.3` | Speed multiplier for SlowMode |
| `fast_modifier` | `2.5` | Speed multiplier for FastMode |
| `acceleration_rate` | `2.0` | Time-based acceleration: multiplier increase per second |
| `max_acceleration` | `3.0` | Cap on time-based acceleration multiplier |

### Scroll Settings

| Key | Default | Description |
|---|---|---|
| `speed` | `3.0` | Scroll speed |
| `deadzone` | `0.20` | Scroll deadzone |

## License

MIT
