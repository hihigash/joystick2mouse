// Configuration model for joystick-to-mouse mapping.
//
// Stored as TOML in %APPDATA%\joystick2mouse\config.toml.
// The Xbox Adaptive Joystick has 1 analog stick (with push), and 6 buttons
// (X1–X4 front, X5–X6 back). Physical buttons map to XInput button constants
// via the [controller_mapping] section.
//
// Button actions use a string format:
//   mouse:left, mouse:right, mouse:middle, mouse:x1, mouse:x2
//   wheel:up, wheel:down, wheel:left, wheel:right
//   key:<vk_code>      (e.g., key:65 for 'A')
//   toggle_drag, slow_mode, fast_mode, toggle_enabled, open_settings
//   none

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

// ── Physical buttons on the Xbox Adaptive Joystick ────────────────────

/// Names of the 7 physical buttons on the Xbox Adaptive Joystick.
pub const PHYSICAL_BUTTONS: &[&str] = &[
    "X1", "X2", "X3", "X4", "X5", "X6", "StickPress",
];

/// Display labels for physical buttons (used in the settings GUI).
pub fn physical_button_display(name: &str) -> &str {
    match name {
        "X1" => "X1 (Front)",
        "X2" => "X2 (Front)",
        "X3" => "X3 (Front)",
        "X4" => "X4 (Front)",
        "X5" => "X5 (Back)",
        "X6" => "X6 (Back)",
        "StickPress" => "Stick Press",
        _ => name,
    }
}

/// All XInput button names that a physical button can map to.
pub const XINPUT_BUTTON_NAMES: &[&str] = &[
    "A", "B", "X", "Y",
    "LB", "RB",
    "Back", "Start",
    "DPadUp", "DPadDown", "DPadLeft", "DPadRight",
    "LeftThumb", "RightThumb",
];

// ── Input action model ────────────────────────────────────────────────

/// An action triggered by a physical button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputAction {
    None,
    MouseButton(MouseBtn),
    WheelEvent(WheelDir),
    KeyPress(u16), // virtual key code
    ToggleDrag,
    SlowMode,
    FastMode,
    ToggleEnabled,
    OpenSettings,
}

/// Mouse button identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

/// Wheel scroll directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelDir {
    Up,
    Down,
    Left,
    Right,
}

/// Button press mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonMode {
    Hold,  // down on press, up on release
    Click, // down+up on press (one-shot)
}

impl InputAction {
    /// Parse from config string (e.g., "mouse:left", "key:65", "toggle_drag").
    pub fn parse(s: &str) -> Self {
        match s {
            "none" | "None" | "" => InputAction::None,
            "mouse:left" => InputAction::MouseButton(MouseBtn::Left),
            "mouse:right" => InputAction::MouseButton(MouseBtn::Right),
            "mouse:middle" => InputAction::MouseButton(MouseBtn::Middle),
            "mouse:x1" => InputAction::MouseButton(MouseBtn::X1),
            "mouse:x2" => InputAction::MouseButton(MouseBtn::X2),
            "wheel:up" => InputAction::WheelEvent(WheelDir::Up),
            "wheel:down" => InputAction::WheelEvent(WheelDir::Down),
            "wheel:left" => InputAction::WheelEvent(WheelDir::Left),
            "wheel:right" => InputAction::WheelEvent(WheelDir::Right),
            "toggle_drag" => InputAction::ToggleDrag,
            "slow_mode" => InputAction::SlowMode,
            "fast_mode" => InputAction::FastMode,
            "toggle_enabled" => InputAction::ToggleEnabled,
            "open_settings" => InputAction::OpenSettings,
            // Legacy format support
            "LeftClick" => InputAction::MouseButton(MouseBtn::Left),
            "RightClick" => InputAction::MouseButton(MouseBtn::Right),
            "MiddleClick" => InputAction::MouseButton(MouseBtn::Middle),
            "ToggleDrag" => InputAction::ToggleDrag,
            "SlowMode" => InputAction::SlowMode,
            "FastMode" => InputAction::FastMode,
            "ToggleEnabled" => InputAction::ToggleEnabled,
            "OpenSettings" => InputAction::OpenSettings,
            "ScrollUp" => InputAction::WheelEvent(WheelDir::Up),
            "ScrollDown" => InputAction::WheelEvent(WheelDir::Down),
            "ScrollLeft" => InputAction::WheelEvent(WheelDir::Left),
            "ScrollRight" => InputAction::WheelEvent(WheelDir::Right),
            other => {
                if let Some(vk_str) = other.strip_prefix("key:") {
                    if let Ok(vk) = vk_str.parse::<u16>() {
                        return InputAction::KeyPress(vk);
                    }
                }
                InputAction::None
            }
        }
    }

    /// Serialize to config string.
    pub fn to_config_string(&self) -> String {
        match self {
            InputAction::None => "none".to_string(),
            InputAction::MouseButton(MouseBtn::Left) => "mouse:left".to_string(),
            InputAction::MouseButton(MouseBtn::Right) => "mouse:right".to_string(),
            InputAction::MouseButton(MouseBtn::Middle) => "mouse:middle".to_string(),
            InputAction::MouseButton(MouseBtn::X1) => "mouse:x1".to_string(),
            InputAction::MouseButton(MouseBtn::X2) => "mouse:x2".to_string(),
            InputAction::WheelEvent(WheelDir::Up) => "wheel:up".to_string(),
            InputAction::WheelEvent(WheelDir::Down) => "wheel:down".to_string(),
            InputAction::WheelEvent(WheelDir::Left) => "wheel:left".to_string(),
            InputAction::WheelEvent(WheelDir::Right) => "wheel:right".to_string(),
            InputAction::KeyPress(vk) => format!("key:{vk}"),
            InputAction::ToggleDrag => "toggle_drag".to_string(),
            InputAction::SlowMode => "slow_mode".to_string(),
            InputAction::FastMode => "fast_mode".to_string(),
            InputAction::ToggleEnabled => "toggle_enabled".to_string(),
            InputAction::OpenSettings => "open_settings".to_string(),
        }
    }

    /// Human-readable display name.
    pub fn display_name(&self) -> String {
        match self {
            InputAction::None => "(None)".to_string(),
            InputAction::MouseButton(MouseBtn::Left) => "Mouse Left".to_string(),
            InputAction::MouseButton(MouseBtn::Right) => "Mouse Right".to_string(),
            InputAction::MouseButton(MouseBtn::Middle) => "Mouse Middle".to_string(),
            InputAction::MouseButton(MouseBtn::X1) => "Mouse X1".to_string(),
            InputAction::MouseButton(MouseBtn::X2) => "Mouse X2".to_string(),
            InputAction::WheelEvent(WheelDir::Up) => "Scroll Up".to_string(),
            InputAction::WheelEvent(WheelDir::Down) => "Scroll Down".to_string(),
            InputAction::WheelEvent(WheelDir::Left) => "Scroll Left".to_string(),
            InputAction::WheelEvent(WheelDir::Right) => "Scroll Right".to_string(),
            InputAction::KeyPress(vk) => vk_display_name(*vk),
            InputAction::ToggleDrag => "Toggle Drag".to_string(),
            InputAction::SlowMode => "Slow Mode".to_string(),
            InputAction::FastMode => "Fast Mode".to_string(),
            InputAction::ToggleEnabled => "Toggle Enabled".to_string(),
            InputAction::OpenSettings => "Open Settings".to_string(),
        }
    }


}

/// App-level actions for the settings dropdown.
pub const APP_ACTIONS: &[(&str, &str)] = &[
    ("none", "(None)"),
    ("toggle_drag", "Toggle Drag"),
    ("slow_mode", "Slow Mode"),
    ("fast_mode", "Fast Mode"),
    ("toggle_enabled", "Toggle Enabled"),
    ("open_settings", "Open Settings"),
];

/// Convert a Windows virtual key code to a human-readable name.
pub fn vk_display_name(vk: u16) -> String {
    match vk {
        0x08 => "Backspace".to_string(),
        0x09 => "Tab".to_string(),
        0x0D => "Enter".to_string(),
        0x10 => "Shift".to_string(),
        0x11 => "Ctrl".to_string(),
        0x12 => "Alt".to_string(),
        0x13 => "Pause".to_string(),
        0x14 => "Caps Lock".to_string(),
        0x1B => "Escape".to_string(),
        0x20 => "Space".to_string(),
        0x21 => "Page Up".to_string(),
        0x22 => "Page Down".to_string(),
        0x23 => "End".to_string(),
        0x24 => "Home".to_string(),
        0x25 => "Left Arrow".to_string(),
        0x26 => "Up Arrow".to_string(),
        0x27 => "Right Arrow".to_string(),
        0x28 => "Down Arrow".to_string(),
        0x2C => "Print Screen".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x30..=0x39 => format!("{}", (vk as u8) as char),
        0x41..=0x5A => format!("{}", (vk as u8) as char),
        0x60..=0x69 => format!("Numpad {}", vk - 0x60),
        0x6A => "Numpad *".to_string(),
        0x6B => "Numpad +".to_string(),
        0x6D => "Numpad -".to_string(),
        0x6E => "Numpad .".to_string(),
        0x6F => "Numpad /".to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x90 => "Num Lock".to_string(),
        0x91 => "Scroll Lock".to_string(),
        0xA0 => "Left Shift".to_string(),
        0xA1 => "Right Shift".to_string(),
        0xA2 => "Left Ctrl".to_string(),
        0xA3 => "Right Ctrl".to_string(),
        0xA4 => "Left Alt".to_string(),
        0xA5 => "Right Alt".to_string(),
        0xBA => ";".to_string(),
        0xBB => "=".to_string(),
        0xBC => ",".to_string(),
        0xBD => "-".to_string(),
        0xBE => ".".to_string(),
        0xBF => "/".to_string(),
        0xC0 => "`".to_string(),
        0xDB => "[".to_string(),
        0xDC => "\\".to_string(),
        0xDD => "]".to_string(),
        0xDE => "'".to_string(),
        _ => format!("VK 0x{vk:02X}"),
    }
}

impl ButtonMode {
    pub fn parse(s: &str) -> Self {
        match s {
            "click" | "Click" => ButtonMode::Click,
            _ => ButtonMode::Hold,
        }
    }

    pub fn to_config_string(self) -> &'static str {
        match self {
            ButtonMode::Hold => "hold",
            ButtonMode::Click => "click",
        }
    }
}

// ── Top-level config ──────────────────────────────────────────────────

/// Top-level application configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "CursorConfig::default")]
    pub cursor: CursorConfig,
    #[serde(default = "ScrollConfig::default")]
    pub scroll: ScrollConfig,
    #[serde(default = "default_controller_mapping")]
    pub controller_mapping: HashMap<String, String>,
    #[serde(default = "default_button_map")]
    pub buttons: HashMap<String, String>,
    #[serde(default = "default_button_modes")]
    pub button_modes: HashMap<String, String>,
    #[serde(default = "default_modifiers")]
    pub modifiers: HashMap<String, String>,
}

/// Cursor movement settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorConfig {
    #[serde(default = "default_base_speed")]
    pub base_speed: f64,
    #[serde(default = "default_exponent")]
    pub exponent: f64,
    #[serde(default = "default_cursor_deadzone")]
    pub deadzone: f64,
    #[serde(default = "default_poll_interval")]
    pub poll_interval_ms: u64,
    #[serde(default = "default_slow_modifier")]
    pub slow_modifier: f64,
    #[serde(default = "default_fast_modifier")]
    pub fast_modifier: f64,
    #[serde(default = "default_acceleration_rate")]
    pub acceleration_rate: f64,
    #[serde(default = "default_max_acceleration")]
    pub max_acceleration: f64,
}

/// Scroll settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrollConfig {
    #[serde(default = "default_scroll_speed")]
    pub speed: f64,
    #[serde(default = "default_scroll_deadzone")]
    pub deadzone: f64,
}

// ── Defaults ──────────────────────────────────────────────────────────

fn default_base_speed() -> f64 { 10.0 }
fn default_exponent() -> f64 { 2.0 }
fn default_cursor_deadzone() -> f64 { 0.15 }
fn default_poll_interval() -> u64 { 4 }
fn default_slow_modifier() -> f64 { 0.3 }
fn default_fast_modifier() -> f64 { 2.5 }
fn default_acceleration_rate() -> f64 { 2.0 }
fn default_max_acceleration() -> f64 { 3.0 }
fn default_scroll_speed() -> f64 { 3.0 }
fn default_scroll_deadzone() -> f64 { 0.20 }

fn default_controller_mapping() -> HashMap<String, String> {
    [
        ("X1", "A"), ("X2", "B"), ("X3", "X"), ("X4", "Y"),
        ("X5", "LB"), ("X6", "RB"), ("StickPress", "LeftThumb"),
    ].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn default_button_map() -> HashMap<String, String> {
    [
        ("X1", "mouse:left"), ("X2", "mouse:right"),
        ("X3", "mouse:middle"), ("X4", "toggle_drag"),
        ("X5", "slow_mode"), ("X6", "none"),
        ("StickPress", "mouse:left"),
    ].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn default_button_modes() -> HashMap<String, String> {
    [
        ("X1", "hold"), ("X2", "click"), ("X3", "click"),
        ("X4", "click"), ("X5", "hold"), ("X6", "hold"),
        ("StickPress", "click"),
    ].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn default_modifiers() -> HashMap<String, String> {
    [("X6", "Scroll")]
        .iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

impl Default for CursorConfig {
    fn default() -> Self {
        Self {
            base_speed: default_base_speed(), exponent: default_exponent(),
            deadzone: default_cursor_deadzone(), poll_interval_ms: default_poll_interval(),
            slow_modifier: default_slow_modifier(), fast_modifier: default_fast_modifier(),
            acceleration_rate: default_acceleration_rate(), max_acceleration: default_max_acceleration(),
        }
    }
}

impl Default for ScrollConfig {
    fn default() -> Self {
        Self { speed: default_scroll_speed(), deadzone: default_scroll_deadzone() }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            cursor: CursorConfig::default(), scroll: ScrollConfig::default(),
            controller_mapping: default_controller_mapping(),
            buttons: default_button_map(), button_modes: default_button_modes(),
            modifiers: default_modifiers(),
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────

/// Resolve a button's action from config.
pub fn resolve_action(config: &AppConfig, phys: &str) -> InputAction {
    config.buttons.get(phys)
        .map(|s| InputAction::parse(s))
        .unwrap_or(InputAction::None)
}

/// Resolve a button's press mode from config.
pub fn resolve_mode(config: &AppConfig, phys: &str) -> ButtonMode {
    config.button_modes.get(phys)
        .map(|s| ButtonMode::parse(s))
        .unwrap_or(ButtonMode::Hold)
}

/// Map a modifier name from the config to a `ModifierMode`.
pub fn resolve_modifier(name: &str) -> ModifierMode {
    match name {
        "Scroll" => ModifierMode::Scroll,
        _ => ModifierMode::None,
    }
}

// ── File I/O ──────────────────────────────────────────────────────────

/// Return the path to the user config file.
pub fn config_path() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(appdata).join("joystick2mouse").join("config.toml")
}

/// Load configuration from disk, or return defaults if the file is missing.
pub fn load_config() -> AppConfig {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(contents) => match toml::from_str::<AppConfig>(&contents) {
            Ok(cfg) => { log::info!("Loaded config from {}", path.display()); cfg }
            Err(e) => { log::warn!("Failed to parse config: {e}. Using defaults."); AppConfig::default() }
        },
        Err(_) => {
            log::info!("No config file found. Using defaults.");
            let cfg = AppConfig::default();
            let _ = save_config(&cfg);
            cfg
        }
    }
}

/// Save configuration to disk.
pub fn save_config(cfg: &AppConfig) -> std::io::Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
    let contents = toml::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    fs::write(&path, contents)?;
    log::info!("Saved config to {}", path.display());
    Ok(())
}

/// Joystick modifier modes activated by holding a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierMode {
    None,
    Scroll,
}

impl ModifierMode {
    pub const ALL: &[(&str, &str)] = &[
        ("None", "(None)"),
        ("Scroll", "Scroll"),
    ];
}
