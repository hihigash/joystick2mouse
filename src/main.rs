// Joystick2Mouse — Xbox Adaptive Joystick to mouse translator.
//
// System-tray application that polls an XInput controller and converts
// joystick/button input into mouse cursor movement, clicks, and scrolling.
// Designed for the Xbox Adaptive Joystick (1 stick, X1-X6 buttons).

#![windows_subsystem = "windows"]

mod acceleration;
mod config;
mod input;
mod mapping;
mod mouse;
mod settings_gui;
mod tray;

use config::{AppConfig, load_config};
use input::{ControllerState, PhysicalButtonState};
use mapping::MappingState;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

fn main() {
    // Allocate a console window for log output when RUST_LOG is set
    if std::env::var("RUST_LOG").is_ok() {
        unsafe { windows::Win32::System::Console::AllocConsole().ok(); }
    }

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .init();

    log::info!("Joystick2Mouse starting");

    let config = Arc::new(Mutex::new(load_config()));
    let mapping_state = Arc::new(Mutex::new(MappingState::default()));

    // Spawn the input polling thread
    let cfg_clone = Arc::clone(&config);
    let map_clone = Arc::clone(&mapping_state);
    thread::spawn(move || {
        input_loop(cfg_clone, map_clone);
    });

    // Run the system-tray message loop on the main thread
    let cfg_tray = Arc::clone(&config);
    let map_tray = Arc::clone(&mapping_state);

    tray::run_message_loop(move |cmd| {
        match cmd {
            tray::TrayCommand::ToggleEnabled => {
                let mut ms = map_tray.lock().unwrap();
                ms.enabled = !ms.enabled;
                tray::set_enabled(ms.enabled);
                log::info!(
                    "Mapping {}",
                    if ms.enabled { "enabled" } else { "disabled" }
                );
            }
            tray::TrayCommand::OpenSettings => {
                let cfg_settings = Arc::clone(&cfg_tray);
                thread::spawn(move || {
                    settings_gui::open_settings(Arc::clone(&cfg_settings));
                    let new_config = config::load_config();
                    *cfg_settings.lock().unwrap() = new_config;
                    log::info!("Config reloaded");
                });
            }
            tray::TrayCommand::Exit => {
                log::info!("Exiting");
            }
        }
    });

    log::info!("Joystick2Mouse exiting");
}

/// Polling loop that runs on a background thread.
fn input_loop(config: Arc<Mutex<AppConfig>>, state: Arc<Mutex<MappingState>>) {
    let mut _prev = ControllerState::default();
    let mut prev_phys = PhysicalButtonState::default();
    let mut was_connected = false;

    loop {
        let poll_ms = {
            config.lock().unwrap().cursor.poll_interval_ms
        };

        // Try all 4 user indices, use the first connected controller
        let mut current = None;
        for idx in 0..4u32 {
            if let Some(s) = input::poll(idx) {
                current = Some(s);
                break;
            }
        }

        match current {
            Some(curr) => {
                if !was_connected {
                    log::info!("Controller connected");
                    was_connected = true;
                }

                let cfg = config.lock().unwrap().clone();

                // Resolve physical button states from XInput via controller_mapping
                let curr_phys = input::resolve_physical(&curr, &cfg);
                let events = input::diff_physical(&prev_phys, &curr_phys, &cfg);

                let mut ms = state.lock().unwrap();
                mapping::process_tick(&cfg, &mut ms, &events, &curr, &curr_phys);

                // Log raw XInput buttons when they change for diagnostics
                if curr.buttons != _prev.buttons {
                    log::debug!("XInput buttons raw: 0x{:04X}", curr.buttons);
                }

                if ms.open_settings_requested {
                    tray::send_command(tray::TrayCommand::OpenSettings);
                }
                tray::set_enabled(ms.enabled);

                _prev = curr;
                prev_phys = curr_phys;
            }
            None => {
                if was_connected {
                    log::info!("Controller disconnected");
                    was_connected = false;
                    _prev = ControllerState::default();
                    prev_phys = PhysicalButtonState::default();
                }
            }
        }

        thread::sleep(Duration::from_millis(poll_ms));
    }
}
