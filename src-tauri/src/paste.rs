//! Typing / pasting text into whatever app currently has focus,
//! using Win32 SendInput (Unicode injection + Ctrl+V).

#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
};

const VK_CONTROL: u16 = 0x11;
const VK_V: u16 = 0x56;

#[cfg(windows)]
fn key_input(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(windows)]
fn send(inputs: &[INPUT]) {
    if inputs.is_empty() {
        return;
    }
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

/// Type text char-by-char via Unicode injection (works with Arabic).
pub fn type_unicode(text: &str) {
    #[cfg(windows)]
    {
        let mut units: Vec<u16> = Vec::new();
        for u in text.encode_utf16() {
            units.push(u);
            if units.len() >= 256 {
                flush_unicode(&units);
                units.clear();
            }
        }
        if !units.is_empty() {
            flush_unicode(&units);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = text;
    }
}

#[cfg(windows)]
fn flush_unicode(units: &[u16]) {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(units.len() * 2);
    for &u in units {
        inputs.push(key_input(0, u, KEYEVENTF_UNICODE));
        inputs.push(key_input(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
    send(&inputs);
}

#[cfg(windows)]
fn send_ctrl_v() {
    let inputs = vec![
        key_input(VK_CONTROL, 0, 0),
        key_input(VK_V, 0, 0),
        key_input(VK_V, 0, KEYEVENTF_KEYUP),
        key_input(VK_CONTROL, 0, KEYEVENTF_KEYUP),
    ];
    send(&inputs);
}

/// Paste `text` into the focused app via the clipboard + Ctrl+V.
/// Optionally restores the previous clipboard contents afterwards.
pub fn paste_text_to_focus(text: &str, restore_clipboard: bool) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("المفروض أفتح الحافظة: {}", e))?;
    let previous: Option<String> = clipboard.get_text().ok();
    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("المفروض أكتب في الحافظة: {}", e))?;
    std::thread::sleep(std::time::Duration::from_millis(80));
    #[cfg(windows)]
    send_ctrl_v();
    if restore_clipboard {
        if let Some(prev) = previous {
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(700));
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(prev);
                }
            });
        }
    }
    Ok(())
}
