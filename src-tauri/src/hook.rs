//! Global low-level keyboard/mouse hooks (WH_KEYBOARD_LL / WH_MOUSE_LL).
//! The configured trigger key drives push-to-talk / toggle dictation from
//! anywhere in Windows, and the key press is swallowed so the focused app
//! never sees it (no stray spaces, no browser back-navigation, ...).

use crate::dictation;
use crate::state::SharedState;
use std::sync::{Mutex, OnceLock};
use tauri::AppHandle;

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();
static SHARED: OnceLock<SharedState> = OnceLock::new();

#[derive(Default)]
struct HookState {
    ctrl_left: bool,
    ctrl_right: bool,
    alt_left: bool,
    alt_right: bool,
    f9_down: bool,
    f8_down: bool,
    space_down: bool,
    mouse4_down: bool,
    mouse5_down: bool,
}

static HOOK_STATE: OnceLock<Mutex<HookState>> = OnceLock::new();

fn hook_state() -> &'static Mutex<HookState> {
    HOOK_STATE.get_or_init(|| Mutex::new(HookState::default()))
}

#[derive(PartialEq)]
enum Action {
    None,
    Toggle,
    Start,
    Stop,
}

fn current_trigger() -> String {
    if let Some(shared) = SHARED.get() {
        if let Ok(g) = shared.lock() {
            return g.settings.trigger.clone();
        }
    }
    "f9_toggle".to_string()
}

fn session_is_active() -> bool {
    if let Some(shared) = SHARED.get() {
        if let Ok(g) = shared.lock() {
            return g.session.is_some();
        }
    }
    false
}

fn spawn_toggle() {
    if let Some(app) = APP_HANDLE.get() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = dictation::toggle_dictation(app).await;
        });
    }
}

fn spawn_start() {
    if let Some(app) = APP_HANDLE.get() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = dictation::start_dictation(app).await;
        });
    }
}

fn spawn_stop() {
    if let Some(app) = APP_HANDLE.get() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = dictation::stop_dictation(app).await;
        });
    }
}

fn do_action(a: Action) {
    match a {
        Action::Toggle => spawn_toggle(),
        Action::Start => spawn_start(),
        Action::Stop => spawn_stop(),
        Action::None => {}
    }
}

// VK codes
const VK_F8: u32 = 0x77;
const VK_F9: u32 = 0x78;
const VK_SPACE: u32 = 0x20;
const VK_CONTROL_LEFT: u32 = 0xA2;
const VK_CONTROL_RIGHT: u32 = 0xA3;
const VK_MENU_LEFT: u32 = 0xA4;
const VK_MENU_RIGHT: u32 = 0xA5;

fn handle_key_event(vk: u32, up: bool) -> bool {
    let trigger = current_trigger();
    let active = session_is_active();
    let mut st = hook_state().lock().unwrap();
    let was_ctrl_right = st.ctrl_right;

    match vk {
        VK_CONTROL_LEFT => st.ctrl_left = !up,
        VK_CONTROL_RIGHT => st.ctrl_right = !up,
        VK_MENU_LEFT => st.alt_left = !up,
        VK_MENU_RIGHT => st.alt_right = !up,
        _ => {}
    }
    let ctrl = st.ctrl_left || st.ctrl_right;
    let alt = st.alt_left || st.alt_right;

    let (action, swallow) = match trigger.as_str() {
        "f9_toggle" if vk == VK_F9 => {
            if !up && !st.f9_down {
                st.f9_down = true;
                (Action::Toggle, true)
            } else {
                if up {
                    st.f9_down = false;
                }
                (Action::None, true)
            }
        }
        "f9_hold" if vk == VK_F9 => {
            if !up && !st.f9_down {
                st.f9_down = true;
                (if active { Action::None } else { Action::Start }, true)
            } else if up {
                st.f9_down = false;
                (Action::Stop, true)
            } else {
                (Action::None, true)
            }
        }
        "f8_toggle" if vk == VK_F8 => {
            if !up && !st.f8_down {
                st.f8_down = true;
                (Action::Toggle, true)
            } else {
                if up {
                    st.f8_down = false;
                }
                (Action::None, true)
            }
        }
        "f8_hold" if vk == VK_F8 => {
            if !up && !st.f8_down {
                st.f8_down = true;
                (if active { Action::None } else { Action::Start }, true)
            } else if up {
                st.f8_down = false;
                (Action::Stop, true)
            } else {
                (Action::None, true)
            }
        }
        "right_ctrl_hold" if vk == VK_CONTROL_RIGHT => {
            if !up && !was_ctrl_right {
                (if active { Action::None } else { Action::Start }, true)
            } else if up {
                (Action::Stop, true)
            } else {
                (Action::None, true)
            }
        }
        "ctrl_alt_space_toggle" if vk == VK_SPACE => {
            let combo = ctrl && alt;
            if !up && !st.space_down {
                st.space_down = true;
                if combo {
                    (Action::Toggle, true)
                } else {
                    (Action::None, false)
                }
            } else if up {
                let was = st.space_down;
                st.space_down = false;
                (Action::None, was && combo)
            } else {
                (Action::None, combo)
            }
        }
        _ => (Action::None, false),
    };
    drop(st);
    do_action(action);
    swallow
}

fn handle_mouse_event(xbutton: u16, down: bool) -> bool {
    let trigger = current_trigger();
    let active = session_is_active();
    let mut st = hook_state().lock().unwrap();

    let down_field = if xbutton == 1 {
        &mut st.mouse4_down
    } else {
        &mut st.mouse5_down
    };
    let already = *down_field;
    *down_field = down;

    let is_m4 = trigger.starts_with("mouse4");
    let is_m5 = trigger.starts_with("mouse5");
    let matches = (xbutton == 1 && is_m4) || (xbutton == 2 && is_m5);
    if !matches {
        return false;
    }
    let (action, swallow) = if trigger.ends_with("_toggle") {
        if down && !already {
            (Action::Toggle, true)
        } else {
            (Action::None, true)
        }
    } else {
        // hold
        if down && !already {
            (if active { Action::None } else { Action::Start }, true)
        } else if !down {
            (Action::Stop, true)
        } else {
            (Action::None, true)
        }
    };
    drop(st);
    do_action(action);
    swallow
}

#[cfg(windows)]
unsafe extern "system" fn keyboard_proc(
    code: i32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, KBDLLHOOKSTRUCT,
    };
    if code < 0 {
        return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
    }
    let info = &*(lparam as *const KBDLLHOOKSTRUCT);
    let injected = info.flags & 0x10 != 0; // LLKHF_INJECTED
    if injected {
        return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
    }
    let up = info.flags & 0x80 != 0; // LLKHF_UP
    if handle_key_event(info.vkCode, up) {
        return 1;
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

#[cfg(windows)]
unsafe extern "system" fn mouse_proc(
    code: i32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, MSLLHOOKSTRUCT,
    };
    const WM_XBUTTONDOWN: usize = 0x020B;
    const WM_XBUTTONUP: usize = 0x020C;
    if code < 0 {
        return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
    }
    if wparam != WM_XBUTTONDOWN && wparam != WM_XBUTTONUP {
        return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
    }
    let info = &*(lparam as *const MSLLHOOKSTRUCT);
    let injected = info.flags & 0x01 != 0; // LLMHF_INJECTED
    if injected {
        return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
    }
    let xbutton = ((info.mouseData >> 16) & 0xFFFF) as u16;
    let down = wparam == WM_XBUTTONDOWN;
    if handle_mouse_event(xbutton, down) {
        return 1;
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn install(app: AppHandle, shared: SharedState) {
    let _ = APP_HANDLE.set(app);
    let _ = SHARED.set(shared);
    #[cfg(windows)]
    std::thread::spawn(|| unsafe {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, MSG,
            WH_KEYBOARD_LL, WH_MOUSE_LL,
        };
        let hmod = GetModuleHandleW(std::ptr::null());
        let _kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hmod, 0);
        let _ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}
