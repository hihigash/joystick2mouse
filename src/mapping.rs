// Button-to-action mapping dispatch.
//
// Translates physical button events and analog stick values into mouse/keyboard
// actions. Supports hold/click modes, joystick modifier modes, and time-based
// cursor acceleration.

use crate::acceleration::{self, AccelerationState};
use crate::config::{
    AppConfig, ButtonMode, InputAction, ModifierMode, WheelDir,
    resolve_action, resolve_mode, resolve_modifier,
};
use crate::input::{ControllerState, PhysicalButtonState, PhysicalEvents};
use crate::mouse;
use std::collections::HashMap;

/// Mutable runtime state for the mapping engine.
pub struct MappingState {
    pub enabled: bool,
    pub dragging: bool,
    pub slow_mode: bool,
    pub fast_mode: bool,
    cursor_accum_x: f64,
    cursor_accum_y: f64,
    scroll_accum_x: f64,
    scroll_accum_y: f64,
    pub open_settings_requested: bool,
    pub accel: AccelerationState,
    /// Active joystick modifier mode (from held button).
    active_modifier: ModifierMode,
    /// Physical button name currently providing the active modifier.
    modifier_button: Option<String>,
    /// Whether joystick was used while a modifier button was held.
    modifier_joystick_used: HashMap<String, bool>,
    /// Track which input actions are currently held down (for release on button up).
    held_actions: HashMap<String, InputAction>,
}

impl Default for MappingState {
    fn default() -> Self {
        Self {
            enabled: true,
            dragging: false,
            slow_mode: false,
            fast_mode: false,
            cursor_accum_x: 0.0,
            cursor_accum_y: 0.0,
            scroll_accum_x: 0.0,
            scroll_accum_y: 0.0,
            open_settings_requested: false,
            accel: AccelerationState::default(),
            active_modifier: ModifierMode::None,
            modifier_button: None,
            modifier_joystick_used: HashMap::new(),
            held_actions: HashMap::new(),
        }
    }
}

/// Process one tick: handle button edges + analog stick.
pub fn process_tick(
    config: &AppConfig,
    state: &mut MappingState,
    events: &PhysicalEvents,
    current: &ControllerState,
    _phys_state: &PhysicalButtonState,
) {
    state.open_settings_requested = false;

    // Handle button press edges
    for phys in &events.pressed {
        log::info!("Button pressed: {phys}");
        let action = resolve_action(config, phys);
        let mode = resolve_mode(config, phys);
        let modifier = config.modifiers.get(phys.as_str())
            .map(|s| resolve_modifier(s))
            .unwrap_or(ModifierMode::None);

        // Activate modifier if this button has one
        if modifier != ModifierMode::None {
            state.active_modifier = modifier;
            state.modifier_button = Some(phys.clone());
            state.modifier_joystick_used.insert(phys.clone(), false);
            log::info!("Modifier activated: {phys} → {modifier:?}");
        }

        // Handle app actions immediately on press
        handle_app_press(&action, state);

        // For non-modifier buttons (or modifier buttons in click mode),
        // handle input actions based on mode
        if modifier == ModifierMode::None {
            if state.enabled {
                fire_input_down(&action, mode, phys, state);
            }
        }
        // Modifier buttons defer their input action to release
    }

    // Handle button release edges
    for phys in &events.released {
        log::info!("Button released: {phys}");
        let action = resolve_action(config, phys);
        let was_modifier_btn = state.modifier_button.as_deref() == Some(phys.as_str());
        let joystick_was_used = state.modifier_joystick_used
            .remove(phys.as_str()).unwrap_or(false);

        if was_modifier_btn {
            log::info!("Modifier deactivated: {phys} (joystick_used={joystick_was_used})");
            state.active_modifier = ModifierMode::None;
            state.modifier_button = None;
            state.scroll_accum_x = 0.0;
            state.scroll_accum_y = 0.0;

            // Fire button action on release only if joystick was NOT used
            if !joystick_was_used && state.enabled {
                fire_input_click(&action);
            }
        } else {
            // Release held input for non-modifier buttons
            fire_input_up(phys, state);
        }

        // Always handle mode releases
        handle_app_release(&action, state);
    }

    if !state.enabled { return; }

    // Stick magnitude for deadzone check
    let sx_norm = (current.left_stick_x as f64) / 32767.0;
    let sy_norm = (current.left_stick_y as f64) / 32768.0;
    let stick_magnitude = (sx_norm * sx_norm + sy_norm * sy_norm).sqrt();
    let stick_active = stick_magnitude > config.cursor.deadzone;

    // Mark joystick as used for modifier tracking
    if stick_active {
        if let Some(ref btn) = state.modifier_button {
            state.modifier_joystick_used.insert(btn.clone(), true);
        }
    }

    // Time-based acceleration
    let time_mult = state.accel.update(
        stick_active, config.cursor.acceleration_rate, config.cursor.max_acceleration,
    );

    let speed_mod = if state.slow_mode {
        config.cursor.slow_modifier
    } else if state.fast_mode {
        config.cursor.fast_modifier
    } else { 1.0 };

    match state.active_modifier {
        ModifierMode::Scroll => {
            let scroll_dx = acceleration::compute_displacement(
                current.left_stick_x, config.scroll.deadzone,
                config.scroll.speed, 1.0, 1.0,
            );
            let scroll_dy = acceleration::compute_displacement(
                current.left_stick_y, config.scroll.deadzone,
                config.scroll.speed, 1.0, 1.0,
            );
            state.scroll_accum_x += scroll_dx;
            state.scroll_accum_y += scroll_dy;
            let sy = state.scroll_accum_y as i32;
            if sy != 0 {
                log::debug!("Scroll V: dy={scroll_dy:.2} accum={:.2} out={}", state.scroll_accum_y, sy * 30);
                mouse::scroll_vertical(sy * 30);
                state.scroll_accum_y -= sy as f64;
            }
            let sx = state.scroll_accum_x as i32;
            if sx != 0 {
                log::debug!("Scroll H: dx={scroll_dx:.2} accum={:.2} out={}", state.scroll_accum_x, sx * 30);
                mouse::scroll_horizontal(sx * 30);
                state.scroll_accum_x -= sx as f64;
            }
        }
        ModifierMode::None => {
            let combined_mod = speed_mod * time_mult;
            let dx = acceleration::compute_displacement(
                current.left_stick_x, config.cursor.deadzone,
                config.cursor.base_speed, config.cursor.exponent, combined_mod,
            );
            let dy = acceleration::compute_displacement(
                current.left_stick_y, config.cursor.deadzone,
                config.cursor.base_speed, config.cursor.exponent, combined_mod,
            );
            state.cursor_accum_x += dx;
            state.cursor_accum_y -= dy;
            let ix = state.cursor_accum_x as i32;
            let iy = state.cursor_accum_y as i32;
            if ix != 0 || iy != 0 {
                mouse::move_relative(ix, iy);
                state.cursor_accum_x -= ix as f64;
                state.cursor_accum_y -= iy as f64;
            }
        }
    }
}

/// Fire input-down based on mode.
fn fire_input_down(action: &InputAction, mode: ButtonMode, phys: &str, state: &mut MappingState) {
    match action {
        InputAction::MouseButton(btn) => {
            match mode {
                ButtonMode::Hold => {
                    mouse::mouse_button_down(*btn);
                    state.held_actions.insert(phys.to_string(), action.clone());
                }
                ButtonMode::Click => {
                    mouse::mouse_button_click(*btn);
                }
            }
        }
        InputAction::KeyPress(vk) => {
            match mode {
                ButtonMode::Hold => {
                    mouse::key_down(*vk);
                    state.held_actions.insert(phys.to_string(), action.clone());
                }
                ButtonMode::Click => {
                    mouse::key_click(*vk);
                }
            }
        }
        InputAction::WheelEvent(dir) => {
            fire_wheel(*dir);
        }
        InputAction::ToggleDrag => {
            state.dragging = !state.dragging;
            if state.dragging { mouse::left_down(); } else { mouse::left_up(); }
        }
        _ => {} // app actions handled in handle_app_press
    }
}

/// Release held input on button release.
fn fire_input_up(phys: &str, state: &mut MappingState) {
    if let Some(action) = state.held_actions.remove(phys) {
        match action {
            InputAction::MouseButton(btn) => mouse::mouse_button_up(btn),
            InputAction::KeyPress(vk) => mouse::key_up(vk),
            _ => {}
        }
    }
}

/// Fire a single click for modifier button release (when joystick wasn't used).
fn fire_input_click(action: &InputAction) {
    match action {
        InputAction::MouseButton(btn) => mouse::mouse_button_click(*btn),
        InputAction::KeyPress(vk) => mouse::key_click(*vk),
        InputAction::WheelEvent(dir) => fire_wheel(*dir),
        InputAction::ToggleDrag => {
            // Can't toggle drag state from here without &mut state, skip
        }
        _ => {}
    }
}

fn fire_wheel(dir: WheelDir) {
    match dir {
        WheelDir::Up => mouse::scroll_vertical(120),
        WheelDir::Down => mouse::scroll_vertical(-120),
        WheelDir::Left => mouse::scroll_horizontal(-120),
        WheelDir::Right => mouse::scroll_horizontal(120),
    }
}

/// Handle app-level actions on button press.
fn handle_app_press(action: &InputAction, state: &mut MappingState) {
    match action {
        InputAction::ToggleEnabled => {
            state.enabled = !state.enabled;
            log::info!("Mapping {}", if state.enabled { "enabled" } else { "disabled" });
        }
        InputAction::OpenSettings => { state.open_settings_requested = true; }
        InputAction::SlowMode => { state.slow_mode = true; }
        InputAction::FastMode => { state.fast_mode = true; }
        _ => {}
    }
}

/// Handle app-level mode deactivation on release.
fn handle_app_release(action: &InputAction, state: &mut MappingState) {
    match action {
        InputAction::SlowMode => { state.slow_mode = false; }
        InputAction::FastMode => { state.fast_mode = false; }
        _ => {}
    }
}
