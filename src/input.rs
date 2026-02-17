// XInput polling module.
//
// Polls the Xbox Adaptive Joystick (or any XInput device) and produces
// state diffs (button press/release edges + analog stick values).
//
// The Adaptive Joystick has only one analog stick and 6 buttons (X1–X6)
// plus a stick press. Physical-to-XInput button mapping is handled by
// the controller_mapping config section.

use crate::config::AppConfig;
use std::collections::HashMap;
use windows::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START,
    XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_STATE, XInputGetState,
};

/// XInput button name → bitmask lookup.
fn xinput_mask(name: &str) -> Option<u16> {
    match name {
        "A" => Some(XINPUT_GAMEPAD_A.0),
        "B" => Some(XINPUT_GAMEPAD_B.0),
        "X" => Some(XINPUT_GAMEPAD_X.0),
        "Y" => Some(XINPUT_GAMEPAD_Y.0),
        "LB" => Some(XINPUT_GAMEPAD_LEFT_SHOULDER.0),
        "RB" => Some(XINPUT_GAMEPAD_RIGHT_SHOULDER.0),
        "Back" => Some(XINPUT_GAMEPAD_BACK.0),
        "Start" => Some(XINPUT_GAMEPAD_START.0),
        "DPadUp" => Some(XINPUT_GAMEPAD_DPAD_UP.0),
        "DPadDown" => Some(XINPUT_GAMEPAD_DPAD_DOWN.0),
        "DPadLeft" => Some(XINPUT_GAMEPAD_DPAD_LEFT.0),
        "DPadRight" => Some(XINPUT_GAMEPAD_DPAD_RIGHT.0),
        "LeftThumb" => Some(XINPUT_GAMEPAD_LEFT_THUMB.0),
        "RightThumb" => Some(XINPUT_GAMEPAD_RIGHT_THUMB.0),
        _ => None,
    }
}

/// Snapshot of controller state.
#[derive(Debug, Clone, Copy, Default)]
#[allow(dead_code)]
pub struct ControllerState {
    pub connected: bool,
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub left_stick_x: i16,
    pub left_stick_y: i16,
    pub right_stick_x: i16,
    pub right_stick_y: i16,
}

/// Physical button state resolved from XInput via controller_mapping.
#[derive(Debug, Clone, Default)]
pub struct PhysicalButtonState {
    /// Map of physical button name → pressed (true/false).
    pressed: HashMap<String, bool>,
}

impl PhysicalButtonState {
    /// Check if a physical button is currently pressed.
    pub fn is_pressed(&self, phys: &str) -> bool {
        self.pressed.get(phys).copied().unwrap_or(false)
    }
}

/// Edge-detected events for physical buttons.
pub struct PhysicalEvents {
    pub pressed: Vec<String>,
    pub released: Vec<String>,
}

/// Resolve physical button states from raw XInput using controller_mapping.
pub fn resolve_physical(
    state: &ControllerState,
    config: &AppConfig,
) -> PhysicalButtonState {
    let mut result = PhysicalButtonState::default();
    for (phys, xinput_name) in &config.controller_mapping {
        if let Some(mask) = xinput_mask(xinput_name) {
            result.pressed.insert(phys.clone(), (state.buttons & mask) != 0);
        }
    }
    result
}

/// Compute press/release edges between two physical button states.
pub fn diff_physical(
    prev: &PhysicalButtonState,
    curr: &PhysicalButtonState,
    config: &AppConfig,
) -> PhysicalEvents {
    let mut pressed = Vec::new();
    let mut released = Vec::new();
    for phys in config.controller_mapping.keys() {
        let was = prev.is_pressed(phys);
        let now = curr.is_pressed(phys);
        if !was && now {
            pressed.push(phys.clone());
        } else if was && !now {
            released.push(phys.clone());
        }
    }
    PhysicalEvents { pressed, released }
}

/// Poll XInput controller at the given user index (0–3).
/// Returns `None` if the controller is not connected.
pub fn poll(user_index: u32) -> Option<ControllerState> {
    let mut state = XINPUT_STATE::default();
    let result = unsafe { XInputGetState(user_index, &mut state) };
    if result != 0 {
        return None;
    }
    let gp: XINPUT_GAMEPAD = state.Gamepad;
    Some(ControllerState {
        connected: true,
        buttons: gp.wButtons.0,
        left_trigger: gp.bLeftTrigger,
        right_trigger: gp.bRightTrigger,
        left_stick_x: gp.sThumbLX,
        left_stick_y: gp.sThumbLY,
        right_stick_x: gp.sThumbRX,
        right_stick_y: gp.sThumbRY,
    })
}
