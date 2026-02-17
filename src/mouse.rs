// Input output module.
//
// Wraps Win32 SendInput to synthesize mouse and keyboard events.

use crate::config::MouseBtn;
use std::mem;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, MOUSE_EVENT_FLAGS,
    SendInput, VIRTUAL_KEY,
};

fn send(inputs: &[INPUT]) {
    if inputs.is_empty() { return; }
    unsafe { SendInput(inputs, mem::size_of::<INPUT>() as i32); }
}

fn mouse_input(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx, dy, mouseData: data as u32,
                dwFlags: flags, time: 0, dwExtraInfo: 0,
            },
        },
    }
}

fn key_input(vk: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

// ── Mouse movement ───────────────────────────────────────────────────

/// Move the cursor by (dx, dy) pixels relative to current position.
pub fn move_relative(dx: i32, dy: i32) {
    if dx == 0 && dy == 0 { return; }
    send(&[mouse_input(MOUSEEVENTF_MOVE, dx, dy, 0)]);
}

// ── Mouse button press/release ───────────────────────────────────────

const XBUTTON1: i32 = 1;
const XBUTTON2: i32 = 2;

fn mouse_btn_flags(btn: MouseBtn) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS, i32) {
    match btn {
        MouseBtn::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        MouseBtn::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        MouseBtn::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        MouseBtn::X1 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1),
        MouseBtn::X2 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2),
    }
}

/// Press a mouse button (hold down).
pub fn mouse_button_down(btn: MouseBtn) {
    let (down, _, data) = mouse_btn_flags(btn);
    send(&[mouse_input(down, 0, 0, data)]);
}

/// Release a mouse button.
pub fn mouse_button_up(btn: MouseBtn) {
    let (_, up, data) = mouse_btn_flags(btn);
    send(&[mouse_input(up, 0, 0, data)]);
}

/// Click a mouse button (press + release).
pub fn mouse_button_click(btn: MouseBtn) {
    let (down, up, data) = mouse_btn_flags(btn);
    send(&[mouse_input(down, 0, 0, data), mouse_input(up, 0, 0, data)]);
}

// ── Legacy convenience functions ─────────────────────────────────────

pub fn left_down() { mouse_button_down(MouseBtn::Left); }
pub fn left_up() { mouse_button_up(MouseBtn::Left); }

// ── Keyboard ─────────────────────────────────────────────────────────

/// Press a keyboard key (hold down).
pub fn key_down(vk: u16) {
    send(&[key_input(vk, KEYBD_EVENT_FLAGS(0))]);
}

/// Release a keyboard key.
pub fn key_up(vk: u16) {
    send(&[key_input(vk, KEYEVENTF_KEYUP)]);
}

/// Press and release a keyboard key.
pub fn key_click(vk: u16) {
    send(&[key_input(vk, KEYBD_EVENT_FLAGS(0)), key_input(vk, KEYEVENTF_KEYUP)]);
}

// ── Scroll ───────────────────────────────────────────────────────────

/// Vertical scroll. Positive = up, negative = down.
pub fn scroll_vertical(amount: i32) {
    if amount == 0 { return; }
    send(&[mouse_input(MOUSEEVENTF_WHEEL, 0, 0, amount)]);
}

/// Horizontal scroll. Positive = right, negative = left.
pub fn scroll_horizontal(amount: i32) {
    if amount == 0 { return; }
    send(&[mouse_input(MOUSEEVENTF_HWHEEL, 0, 0, amount)]);
}
