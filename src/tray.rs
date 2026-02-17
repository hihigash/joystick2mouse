// System tray icon module.
//
// Creates a hidden window, a notification-area icon with a context menu,
// and dispatches tray events back to the application.

use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, IDI_APPLICATION, LoadImageW,
    IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, MF_CHECKED, MF_STRING, MF_UNCHECKED, MSG,
    PostMessageW, PostQuitMessage, RegisterClassExW, SetForegroundWindow, SetMenuDefaultItem,
    TrackPopupMenu, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_COMMAND, WM_DESTROY, WM_USER,
    WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};
use windows::core::w;

const WM_TRAY: u32 = WM_USER + 1;
const ID_TOGGLE: u16 = 1001;
const ID_SETTINGS: u16 = 1002;
const ID_EXIT: u16 = 1003;

static TRAY_ENABLED: AtomicBool = AtomicBool::new(true);

/// Signals from the tray to the main loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ToggleEnabled,
    OpenSettings,
    Exit,
}

// Global channel sender – set once during init.
static COMMAND_TX: std::sync::OnceLock<std::sync::mpsc::Sender<TrayCommand>> = std::sync::OnceLock::new();

/// Update the "enabled" flag shown in the tray menu.
pub fn set_enabled(enabled: bool) {
    TRAY_ENABLED.store(enabled, Ordering::SeqCst);
}

/// Initialize the tray icon and run the Win32 message loop.
/// This function blocks and should be called on the main thread.
/// Returns a receiver for tray commands.
pub fn run_message_loop(cmd_rx_callback: impl FnMut(TrayCommand) + 'static) {
    // We store a boxed callback in a thread-local for the wndproc to call.
    // But since we're on the main thread and this is single-threaded, we use
    // a simpler approach: the message loop dispatches commands after GetMessage.
    unsafe {
        let (tx, rx) = std::sync::mpsc::channel::<TrayCommand>();
        let _ = COMMAND_TX.set(tx);

        let hinstance = GetModuleHandleW(None).unwrap();

        let class_name = w!("Joystick2MouseTray");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(tray_wndproc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            class_name,
            w!("Joystick2Mouse"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .unwrap();

        add_tray_icon(hwnd);

        let mut msg = MSG::default();
        let mut callback = cmd_rx_callback;

        loop {
            // Drain commands from the channel
            while let Ok(cmd) = rx.try_recv() {
                callback(cmd);
            }

            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 == 0 || ret.0 == -1 {
                break;
            }

            // Check for commands generated during message dispatch
            DispatchMessageW(&msg);

            // Drain again after dispatch
            while let Ok(cmd) = rx.try_recv() {
                callback(cmd);
            }
        }

        remove_tray_icon(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

/// Post WM_QUIT to the message loop from another thread.
#[allow(dead_code)]
pub fn quit() {
    unsafe {
        PostQuitMessage(0);
    }
}

/// Send a custom tray command (e.g., from the input thread to open settings).
pub fn send_command(cmd: TrayCommand) {
    if let Some(tx) = COMMAND_TX.get() {
        let _ = tx.send(cmd);
    }
}

// ── Internal ──────────────────────────────────────────────────────────

unsafe fn add_tray_icon(hwnd: HWND) { unsafe {
    let hicon = LoadImageW(
        None,
        IDI_APPLICATION,
        IMAGE_ICON,
        0,
        0,
        LR_DEFAULTSIZE | LR_SHARED,
    )
    .ok()
    .map(|h| windows::Win32::UI::WindowsAndMessaging::HICON(h.0));

    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        ..Default::default()
    };
    if let Some(icon) = hicon {
        nid.hIcon = icon;
    }

    let tip = "Joystick2Mouse";
    let tip_wide: Vec<u16> = tip.encode_utf16().collect();
    let len = tip_wide.len().min(nid.szTip.len() - 1);
    nid.szTip[..len].copy_from_slice(&tip_wide[..len]);

    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}}

unsafe fn remove_tray_icon(hwnd: HWND) { unsafe {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}}

unsafe fn show_context_menu(hwnd: HWND) { unsafe {
    let menu = CreatePopupMenu().unwrap();
    let enabled = TRAY_ENABLED.load(Ordering::SeqCst);

    let enable_text = if enabled {
        w!("Disable")
    } else {
        w!("Enable")
    };

    let check_flag = if enabled { MF_CHECKED } else { MF_UNCHECKED };
    let _ = AppendMenuW(menu, MF_STRING | check_flag, ID_TOGGLE as usize, enable_text);
    let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS as usize, w!("Settings..."));
    let _ = AppendMenuW(menu, MF_STRING, ID_EXIT as usize, w!("Exit"));
    let _ = SetMenuDefaultItem(menu, ID_EXIT as u32, 0);

    let mut pt = windows::Win32::Foundation::POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, None, hwnd, None);
    // Send a benign message so TrackPopupMenu returns
    let _ = PostMessageW(Some(hwnd), 0, WPARAM(0), LPARAM(0));
}}

unsafe extern "system" fn tray_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT { unsafe {
    match msg {
        WM_TRAY => {
            let event = (lparam.0 & 0xFFFF) as u32;
            // WM_RBUTTONUP or WM_CONTEXTMENU
            if event == 0x0205 || event == 0x007B {
                show_context_menu(hwnd);
            }
            // WM_LBUTTONDBLCLK – open settings on double-click
            if event == 0x0203 {
                if let Some(tx) = COMMAND_TX.get() {
                    let _ = tx.send(TrayCommand::OpenSettings);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as u16;
            if let Some(tx) = COMMAND_TX.get() {
                match id {
                    ID_TOGGLE => {
                        let _ = tx.send(TrayCommand::ToggleEnabled);
                    }
                    ID_SETTINGS => {
                        let _ = tx.send(TrayCommand::OpenSettings);
                    }
                    ID_EXIT => {
                        let _ = tx.send(TrayCommand::Exit);
                        PostQuitMessage(0);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}}
