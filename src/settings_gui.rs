// Settings GUI — native Win32 dialog with input capture mode.
//
// Redesigned for the Xbox Adaptive Joystick with an "Assign" button per
// physical button that captures keyboard/mouse/wheel input via low-level hooks.

use crate::config::{
    AppConfig, ButtonMode, InputAction, ModifierMode, MouseBtn, WheelDir,
    APP_ACTIONS, PHYSICAL_BUTTONS, XINPUT_BUTTON_NAMES,
    load_config, physical_button_display, save_config,
};
use std::sync::{Arc, Mutex, OnceLock};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, CreateFontW, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DEFAULT_QUALITY, HBRUSH, HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const CBS_DROPDOWNLIST: u32 = 0x0003;
const BS_GROUPBOX: u32 = 0x0007;
const ES_READONLY: u32 = 0x0800;

// Control IDs
const ID_SAVE: i32 = 2001;
const ID_CANCEL: i32 = 2002;
const ID_BASE_SPEED: i32 = 4001;
const ID_EXPONENT: i32 = 4002;
const ID_DEADZONE: i32 = 4003;
const ID_ACCEL_RATE: i32 = 4004;
const ID_MAX_ACCEL: i32 = 4005;
const ID_SCROLL_SPEED: i32 = 4006;
const ID_SCROLL_DZ: i32 = 4007;
const ID_XINPUT_BASE: i32 = 5000;
const ID_DISPLAY_BASE: i32 = 5100;
const ID_ASSIGN_BASE: i32 = 5200;
const ID_APP_BASE: i32 = 5300;
const ID_MODE_BASE: i32 = 5400;
const ID_MODIFIER_BASE: i32 = 5500;

// Layout
const WIN_W: i32 = 820;
const WIN_H: i32 = 660;
const MARGIN: i32 = 10;
const GROUP_X: i32 = MARGIN;
const GROUP_W: i32 = WIN_W - MARGIN * 2 - 16;
const LABEL_X: i32 = GROUP_X + 12;
const EDIT_X: i32 = 150;
const CTRL_W_EDIT: i32 = 80;
const ROW_H: i32 = 26;

// Capture mode
const WM_CAPTURE_DONE: u32 = WM_APP + 1;

static CAPTURED_ACTION: OnceLock<Mutex<Option<InputAction>>> = OnceLock::new();
// HWND is not Send, so wrap in a usize for cross-hook communication.
static CAPTURE_HWND: OnceLock<Mutex<usize>> = OnceLock::new();

fn captured_action_store() -> &'static Mutex<Option<InputAction>> {
    CAPTURED_ACTION.get_or_init(|| Mutex::new(None))
}
fn capture_hwnd_store() -> &'static Mutex<usize> {
    CAPTURE_HWND.get_or_init(|| Mutex::new(0))
}

fn post_capture_done() {
    let raw = *capture_hwnd_store().lock().unwrap();
    if raw != 0 {
        let hwnd = HWND(raw as *mut _);
        unsafe { PostMessageW(Some(hwnd), WM_CAPTURE_DONE, WPARAM(0), LPARAM(0)).unwrap(); }
    }
}

struct ButtonEditState {
    action: InputAction,
}

static BUTTON_STATES: OnceLock<Mutex<Vec<ButtonEditState>>> = OnceLock::new();
fn button_states() -> &'static Mutex<Vec<ButtonEditState>> {
    BUTTON_STATES.get_or_init(|| Mutex::new(Vec::new()))
}

static CAPTURING_INDEX: OnceLock<Mutex<Option<usize>>> = OnceLock::new();
fn capturing_index() -> &'static Mutex<Option<usize>> {
    CAPTURING_INDEX.get_or_init(|| Mutex::new(None))
}

/// Open the settings window. Blocks until closed.
pub fn open_settings(_shared_config: Arc<Mutex<AppConfig>>) {
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);

        let config = load_config();
        {
            let mut states = button_states().lock().unwrap();
            states.clear();
            for &phys in PHYSICAL_BUTTONS {
                let action = config.buttons.get(phys)
                    .map(|s| InputAction::parse(s)).unwrap_or(InputAction::None);
                states.push(ButtonEditState { action });
            }
        }

        let hinstance = GetModuleHandleW(None).unwrap();
        let class_name = w!("J2MSettings");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(settings_wndproc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 as usize + 1) as *mut _),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_DLGMODALFRAME, class_name,
            w!("Joystick2Mouse Settings"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT, CW_USEDEFAULT, WIN_W, WIN_H,
            None, None, Some(hinstance.into()), None,
        ).unwrap();

        let font = create_ui_font();
        build_controls(hwnd, &config, font);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        loop {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 == 0 || ret.0 == -1 { break; }
            if IsDialogMessageW(hwnd, &msg).as_bool() { continue; }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ── Fonts ─────────────────────────────────────────────────────────────

unsafe fn create_ui_font() -> HFONT { unsafe {
    CreateFontW(-14, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY,
        DEFAULT_PITCH.0 as u32, w!("Segoe UI"))
}}

unsafe fn create_bold_font() -> HFONT { unsafe {
    CreateFontW(-14, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY,
        DEFAULT_PITCH.0 as u32, w!("Segoe UI"))
}}

// ── Control helpers ───────────────────────────────────────────────────

unsafe fn set_font(hwnd: HWND, font: HFONT) { unsafe {
    SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
}}

unsafe fn create_child(
    class: PCWSTR, text: &str, style: WINDOW_STYLE,
    x: i32, y: i32, w: i32, h: i32,
    parent: HWND, id: i32, font: HFONT,
) -> HWND { unsafe {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let hwnd = CreateWindowExW(
        Default::default(), class, PCWSTR(wide.as_ptr()),
        WS_CHILD | WS_VISIBLE | style,
        x, y, w, h, Some(parent), Some(HMENU(id as *mut _)), None, None,
    ).unwrap();
    set_font(hwnd, font);
    hwnd
}}

unsafe fn create_label(p: HWND, t: &str, x: i32, y: i32, w: i32, f: HFONT) { unsafe {
    create_child(w!("STATIC"), t, WINDOW_STYLE(0), x, y, w, 18, p, 0, f);
}}

unsafe fn create_edit(p: HWND, t: &str, x: i32, y: i32, w: i32, id: i32, f: HFONT) -> HWND { unsafe {
    create_child(w!("EDIT"), t, WS_BORDER | WS_TABSTOP, x, y, w, 22, p, id, f)
}}

#[allow(dead_code)]
unsafe fn create_readonly_edit(p: HWND, t: &str, x: i32, y: i32, w: i32, id: i32, f: HFONT) -> HWND { unsafe {
    create_child(w!("EDIT"), t, WS_BORDER | WINDOW_STYLE(ES_READONLY), x, y, w, 22, p, id, f)
}}

unsafe fn create_combo(p: HWND, x: i32, y: i32, w: i32, id: i32, f: HFONT) -> HWND { unsafe {
    create_child(w!("COMBOBOX"), "",
        WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST),
        x, y, w, 300, p, id, f)
}}

unsafe fn create_group(p: HWND, t: &str, x: i32, y: i32, w: i32, h: i32, f: HFONT) { unsafe {
    create_child(w!("BUTTON"), t, WINDOW_STYLE(BS_GROUPBOX), x, y, w, h, p, 0, f);
}}

unsafe fn create_button(p: HWND, t: &str, x: i32, y: i32, w: i32, h: i32, id: i32, f: HFONT) { unsafe {
    create_child(w!("BUTTON"), t, WS_TABSTOP, x, y, w, h, p, id, f);
}}

unsafe fn set_edit_text(hwnd: HWND, id: i32, text: &str) { unsafe {
    let ctrl = GetDlgItem(Some(hwnd), id).unwrap();
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    SetWindowTextW(ctrl, PCWSTR(wide.as_ptr())).unwrap();
}}

// ── Build controls ────────────────────────────────────────────────────

unsafe fn build_controls(hwnd: HWND, config: &AppConfig, font: HFONT) { unsafe {
    let bold = create_bold_font();
    let mut y: i32;

    // Cursor Settings
    let cursor_h = 14 + 5 * ROW_H + 8;
    create_group(hwnd, "  Cursor Settings  ", GROUP_X, 6, GROUP_W, cursor_h, bold);
    y = 24;
    let pairs: &[(&str, i32, String)] = &[
        ("Base Speed:", ID_BASE_SPEED, format!("{:.1}", config.cursor.base_speed)),
        ("Exponent:", ID_EXPONENT, format!("{:.1}", config.cursor.exponent)),
        ("Deadzone:", ID_DEADZONE, format!("{:.2}", config.cursor.deadzone)),
        ("Accel. Rate:", ID_ACCEL_RATE, format!("{:.1}", config.cursor.acceleration_rate)),
        ("Max Accel.:", ID_MAX_ACCEL, format!("{:.1}", config.cursor.max_acceleration)),
    ];
    for (label, id, val) in pairs {
        create_label(hwnd, label, LABEL_X, y + 3, 110, font);
        create_edit(hwnd, val, EDIT_X, y, CTRL_W_EDIT, *id, font);
        y += ROW_H;
    }

    // Scroll Settings
    y = 6 + cursor_h + 6;
    let scroll_y = y;
    let scroll_h = 14 + 2 * ROW_H + 8;
    create_group(hwnd, "  Scroll Settings  ", GROUP_X, y, GROUP_W, scroll_h, bold);
    y += 20;
    create_label(hwnd, "Speed:", LABEL_X, y + 3, 110, font);
    create_edit(hwnd, &format!("{:.1}", config.scroll.speed), EDIT_X, y, CTRL_W_EDIT, ID_SCROLL_SPEED, font);
    y += ROW_H;
    create_label(hwnd, "Deadzone:", LABEL_X, y + 3, 110, font);
    create_edit(hwnd, &format!("{:.2}", config.scroll.deadzone), EDIT_X, y, CTRL_W_EDIT, ID_SCROLL_DZ, font);

    // Button Configuration
    y = scroll_y + scroll_h + 6;
    let btn_count = PHYSICAL_BUTTONS.len() as i32;
    let mappings_h = 14 + (btn_count + 1) * ROW_H + 12;
    create_group(hwnd, "  Button Configuration  ", GROUP_X, y, GROUP_W, mappings_h, bold);
    y += 20;

    // Column headers
    let col_label = LABEL_X;
    let col_xi = 95;
    let col_disp = 210;
    let col_assign = 345;
    let col_app = 410;
    let col_mode = 545;
    let col_mod = 640;
    let w_xi = 108;
    let w_disp = 130;
    let w_app = 128;
    let w_mode = 85;
    let w_mod = 135;

    create_label(hwnd, "Button", col_label, y + 2, 70, bold);
    create_label(hwnd, "XInput", col_xi, y + 2, 60, bold);
    create_label(hwnd, "Action", col_disp, y + 2, 80, bold);
    create_label(hwnd, "App Action", col_app, y + 2, 80, bold);
    create_label(hwnd, "Mode", col_mode, y + 2, 50, bold);
    create_label(hwnd, "Modifier", col_mod, y + 2, 70, bold);
    y += ROW_H;

    for (i, &phys) in PHYSICAL_BUTTONS.iter().enumerate() {
        let display = physical_button_display(phys);
        create_label(hwnd, display, col_label, y + 3, 85, font);

        // XInput combo
        let xi_combo = create_combo(hwnd, col_xi, y, w_xi, ID_XINPUT_BASE + i as i32, font);
        let cur_xi = config.controller_mapping.get(phys).map(|s| s.as_str()).unwrap_or("A");
        let mut xi_sel = 0i32;
        for (j, &name) in XINPUT_BUTTON_NAMES.iter().enumerate() {
            let w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            SendMessageW(xi_combo, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
            if name == cur_xi { xi_sel = j as i32; }
        }
        SendMessageW(xi_combo, CB_SETCURSEL, Some(WPARAM(xi_sel as usize)), None);

        // Action display (readonly)
        let action = config.buttons.get(phys)
            .map(|s| InputAction::parse(s)).unwrap_or(InputAction::None);
        create_readonly_edit(hwnd, &action.display_name(), col_disp, y, w_disp,
            ID_DISPLAY_BASE + i as i32, font);

        // Assign button
        create_button(hwnd, "Assign", col_assign, y, 58, 22, ID_ASSIGN_BASE + i as i32, font);

        // App action combo
        let app_combo = create_combo(hwnd, col_app, y, w_app, ID_APP_BASE + i as i32, font);
        let cur_str = config.buttons.get(phys).map(|s| s.as_str()).unwrap_or("none");
        let mut app_sel = 0i32;
        for (j, &(value, label)) in APP_ACTIONS.iter().enumerate() {
            let w: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
            SendMessageW(app_combo, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
            if value == cur_str { app_sel = j as i32; }
        }
        SendMessageW(app_combo, CB_SETCURSEL, Some(WPARAM(app_sel as usize)), None);

        // Mode combo
        let mode_combo = create_combo(hwnd, col_mode, y, w_mode, ID_MODE_BASE + i as i32, font);
        let cur_mode = config.button_modes.get(phys).map(|s| s.as_str()).unwrap_or("hold");
        for &label in &["Hold", "Click"] {
            let w: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
            SendMessageW(mode_combo, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
        }
        let mode_sel = if cur_mode == "click" { 1usize } else { 0 };
        SendMessageW(mode_combo, CB_SETCURSEL, Some(WPARAM(mode_sel)), None);

        // Modifier combo
        let mod_combo = create_combo(hwnd, col_mod, y, w_mod, ID_MODIFIER_BASE + i as i32, font);
        let cur_mod = config.modifiers.get(phys).map(|s| s.as_str()).unwrap_or("None");
        let mut mod_sel = 0i32;
        for (j, &(value, label)) in ModifierMode::ALL.iter().enumerate() {
            let w: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
            SendMessageW(mod_combo, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
            if value == cur_mod { mod_sel = j as i32; }
        }
        SendMessageW(mod_combo, CB_SETCURSEL, Some(WPARAM(mod_sel as usize)), None);

        y += ROW_H;
    }

    // Save / Cancel
    y += 10;
    let center = (WIN_W - 16) / 2;
    create_button(hwnd, "Save", center - 110, y, 100, 30, ID_SAVE, font);
    create_button(hwnd, "Cancel", center + 10, y, 100, 30, ID_CANCEL, font);
}}

// ── Read controls ─────────────────────────────────────────────────────

unsafe fn read_edit_text(hwnd: HWND, id: i32) -> String { unsafe {
    let ctrl = GetDlgItem(Some(hwnd), id).unwrap();
    let len = GetWindowTextLengthW(ctrl) as usize;
    let mut buf = vec![0u16; len + 1];
    GetWindowTextW(ctrl, &mut buf);
    String::from_utf16_lossy(&buf[..len])
}}

unsafe fn read_combo_sel(hwnd: HWND, id: i32) -> usize { unsafe {
    let ctrl = GetDlgItem(Some(hwnd), id).unwrap();
    SendMessageW(ctrl, CB_GETCURSEL, None, None).0 as usize
}}

unsafe fn save_from_controls(hwnd: HWND) { unsafe {
    let mut cfg = load_config();

    if let Ok(v) = read_edit_text(hwnd, ID_BASE_SPEED).parse::<f64>() { cfg.cursor.base_speed = v; }
    if let Ok(v) = read_edit_text(hwnd, ID_EXPONENT).parse::<f64>() { cfg.cursor.exponent = v; }
    if let Ok(v) = read_edit_text(hwnd, ID_DEADZONE).parse::<f64>() { cfg.cursor.deadzone = v; }
    if let Ok(v) = read_edit_text(hwnd, ID_ACCEL_RATE).parse::<f64>() { cfg.cursor.acceleration_rate = v; }
    if let Ok(v) = read_edit_text(hwnd, ID_MAX_ACCEL).parse::<f64>() { cfg.cursor.max_acceleration = v; }
    if let Ok(v) = read_edit_text(hwnd, ID_SCROLL_SPEED).parse::<f64>() { cfg.scroll.speed = v; }
    if let Ok(v) = read_edit_text(hwnd, ID_SCROLL_DZ).parse::<f64>() { cfg.scroll.deadzone = v; }

    let states = button_states().lock().unwrap();
    for (i, &phys) in PHYSICAL_BUTTONS.iter().enumerate() {
        let xi_sel = read_combo_sel(hwnd, ID_XINPUT_BASE + i as i32);
        if xi_sel < XINPUT_BUTTON_NAMES.len() {
            cfg.controller_mapping.insert(phys.to_string(), XINPUT_BUTTON_NAMES[xi_sel].to_string());
        }
        if i < states.len() {
            cfg.buttons.insert(phys.to_string(), states[i].action.to_config_string());
        }
        let mode_sel = read_combo_sel(hwnd, ID_MODE_BASE + i as i32);
        let mode = if mode_sel == 1 { ButtonMode::Click } else { ButtonMode::Hold };
        cfg.button_modes.insert(phys.to_string(), mode.to_config_string().to_string());
        let mod_sel = read_combo_sel(hwnd, ID_MODIFIER_BASE + i as i32);
        if mod_sel < ModifierMode::ALL.len() {
            let v = ModifierMode::ALL[mod_sel].0;
            if v == "None" { cfg.modifiers.remove(phys); }
            else { cfg.modifiers.insert(phys.to_string(), v.to_string()); }
        }
    }

    if let Err(e) = save_config(&cfg) { log::error!("Failed to save config: {e}"); }
    else { log::info!("Settings saved"); }
}}

// ── Input capture ─────────────────────────────────────────────────────

unsafe fn start_capture(settings_hwnd: HWND, btn_index: usize) { unsafe {
    *capturing_index().lock().unwrap() = Some(btn_index);
    *captured_action_store().lock().unwrap() = None;
    *capture_hwnd_store().lock().unwrap() = settings_hwnd.0 as usize;

    set_edit_text(settings_hwnd, ID_DISPLAY_BASE + btn_index as i32, "Press any input...");

    let kb_hook = SetWindowsHookExW(
        WINDOWS_HOOK_ID(13), // WH_KEYBOARD_LL
        Some(ll_keyboard_proc), None, 0,
    );
    let mouse_hook = SetWindowsHookExW(
        WINDOWS_HOOK_ID(14), // WH_MOUSE_LL
        Some(ll_mouse_proc), None, 0,
    );
    if let Ok(h) = kb_hook {
        SetPropW(settings_hwnd, w!("kb_hook"),
            Some(windows::Win32::Foundation::HANDLE(h.0))).unwrap();
    }
    if let Ok(h) = mouse_hook {
        SetPropW(settings_hwnd, w!("mouse_hook"),
            Some(windows::Win32::Foundation::HANDLE(h.0))).unwrap();
    }
}}

unsafe fn finish_capture(hwnd: HWND) { unsafe {
    let kb_h = GetPropW(hwnd, w!("kb_hook"));
    if !kb_h.is_invalid() {
        let _ = UnhookWindowsHookEx(HHOOK(kb_h.0));
        let _ = RemovePropW(hwnd, w!("kb_hook"));
    }
    let mouse_h = GetPropW(hwnd, w!("mouse_hook"));
    if !mouse_h.is_invalid() {
        let _ = UnhookWindowsHookEx(HHOOK(mouse_h.0));
        let _ = RemovePropW(hwnd, w!("mouse_hook"));
    }

    let captured = captured_action_store().lock().unwrap().take();
    let idx = capturing_index().lock().unwrap().take();

    if let (Some(action), Some(i)) = (captured, idx) {
        set_edit_text(hwnd, ID_DISPLAY_BASE + i as i32, &action.display_name());
        let mut states = button_states().lock().unwrap();
        if i < states.len() { states[i].action = action; }
        // Reset app combo to (None)
        let app_ctrl = GetDlgItem(Some(hwnd), ID_APP_BASE + i as i32).unwrap();
        SendMessageW(app_ctrl, CB_SETCURSEL, Some(WPARAM(0)), None);
    } else if let Some(i) = idx {
        let states = button_states().lock().unwrap();
        if i < states.len() {
            set_edit_text(hwnd, ID_DISPLAY_BASE + i as i32, &states[i].action.display_name());
        }
    }
}}

unsafe extern "system" fn ll_keyboard_proc(
    code: i32, wparam: WPARAM, lparam: LPARAM,
) -> LRESULT { unsafe {
    if code >= 0 && (wparam.0 == WM_KEYDOWN as usize || wparam.0 == WM_SYSKEYDOWN as usize) {
        let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let vk = info.vkCode as u16;
        if vk == 0x1B { // ESC cancels
            *captured_action_store().lock().unwrap() = None;
            post_capture_done();
            return LRESULT(1);
        }
        *captured_action_store().lock().unwrap() = Some(InputAction::KeyPress(vk));
        post_capture_done();
        return LRESULT(1);
    }
    CallNextHookEx(None, code, wparam, lparam)
}}

unsafe extern "system" fn ll_mouse_proc(
    code: i32, wparam: WPARAM, lparam: LPARAM,
) -> LRESULT { unsafe {
    if code >= 0 {
        let action = match wparam.0 as u32 {
            WM_LBUTTONDOWN => Some(InputAction::MouseButton(MouseBtn::Left)),
            WM_RBUTTONDOWN => Some(InputAction::MouseButton(MouseBtn::Right)),
            WM_MBUTTONDOWN => Some(InputAction::MouseButton(MouseBtn::Middle)),
            WM_XBUTTONDOWN => {
                let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                let xbutton = (info.mouseData >> 16) & 0xFFFF;
                if xbutton == 1 { Some(InputAction::MouseButton(MouseBtn::X1)) }
                else { Some(InputAction::MouseButton(MouseBtn::X2)) }
            }
            WM_MOUSEWHEEL => {
                let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                let delta = (info.mouseData >> 16) as i16;
                if delta > 0 { Some(InputAction::WheelEvent(WheelDir::Up)) }
                else { Some(InputAction::WheelEvent(WheelDir::Down)) }
            }
            WM_MOUSEHWHEEL => {
                let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                let delta = (info.mouseData >> 16) as i16;
                if delta > 0 { Some(InputAction::WheelEvent(WheelDir::Right)) }
                else { Some(InputAction::WheelEvent(WheelDir::Left)) }
            }
            _ => None,
        };
        if let Some(act) = action {
            *captured_action_store().lock().unwrap() = Some(act);
            post_capture_done();
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}}

// ── Window procedure ─────────────────────────────────────────────────

unsafe extern "system" fn settings_wndproc(
    hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM,
) -> LRESULT { unsafe {
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let note = ((wparam.0 >> 16) & 0xFFFF) as u16;
            if note == 0 { // BN_CLICKED
                match id {
                    ID_SAVE => { save_from_controls(hwnd); let _ = DestroyWindow(hwnd); }
                    ID_CANCEL => { let _ = DestroyWindow(hwnd); }
                    _ => {
                        let a_start = ID_ASSIGN_BASE;
                        let a_end = ID_ASSIGN_BASE + PHYSICAL_BUTTONS.len() as i32;
                        if id >= a_start && id < a_end {
                            start_capture(hwnd, (id - ID_ASSIGN_BASE) as usize);
                        }
                    }
                }
            }
            if note == 1 { // CBN_SELCHANGE
                let app_start = ID_APP_BASE;
                let app_end = ID_APP_BASE + PHYSICAL_BUTTONS.len() as i32;
                if id >= app_start && id < app_end {
                    let idx = (id - ID_APP_BASE) as usize;
                    let sel = read_combo_sel(hwnd, id);
                    if sel < APP_ACTIONS.len() {
                        let action = InputAction::parse(APP_ACTIONS[sel].0);
                        set_edit_text(hwnd, ID_DISPLAY_BASE + idx as i32, &action.display_name());
                        let mut states = button_states().lock().unwrap();
                        if idx < states.len() { states[idx].action = action; }
                    }
                }
            }
            LRESULT(0)
        }
        WM_CAPTURE_DONE => { finish_capture(hwnd); LRESULT(0) }
        WM_CLOSE => { let _ = DestroyWindow(hwnd); LRESULT(0) }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}}
