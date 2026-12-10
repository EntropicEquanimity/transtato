//! Tab shortcuts (Ctrl+T/W/Tab/Shift+Tab/Shift+T) while focus is inside a page webview.
//! DOM key listeners in the main webview never see those keys, so WebView2's
//! `AcceleratorKeyPressed` is hooked natively. A web page can't trigger it.

use tauri::AppHandle;

const VK_TAB: u32 = 0x09;
const VK_T: u32 = 0x54;
const VK_W: u32 = 0x57;

/// Maps a key-down with Ctrl held to the `tab-shortcut` payload.
pub fn shortcut_for(ctrl: bool, shift: bool, vk: u32) -> Option<&'static str> {
    if !ctrl {
        return None;
    }
    match (vk, shift) {
        (VK_T, false) => Some("new"),
        (VK_T, true) => Some("reopen"),
        (VK_W, false) => Some("close"),
        (VK_TAB, false) => Some("next"),
        (VK_TAB, true) => Some("prev"),
        _ => None,
    }
}

/// Hooks the tab shortcuts onto a tab webview's controller. Windows only.
#[cfg(windows)]
pub fn install(w: &tauri::webview::PlatformWebview, app: AppHandle) {
    use tauri::Emitter;
    use webview2_com::AcceleratorKeyPressedEventHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};

    let down = |vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| unsafe { GetKeyState(vk.0 as i32) < 0 };
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        unsafe {
            let mut kind = Default::default();
            args.KeyEventKind(&mut kind)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
                return Ok(());
            }
            let mut vk = 0u32;
            args.VirtualKey(&mut vk)?;
            if let Some(action) = shortcut_for(down(VK_CONTROL), down(VK_SHIFT), vk) {
                args.SetHandled(true)?;
                let _ = app.emit_to("main", "tab-shortcut", action);
            }
        }
        Ok(())
    }));
    unsafe {
        let mut token = 0i64;
        if let Err(e) = w.controller().add_AcceleratorKeyPressed(&handler, &mut token) {
            eprintln!("[transtato] add_AcceleratorKeyPressed failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_ctrl_combos() {
        assert_eq!(shortcut_for(true, false, 0x54), Some("new"));
        assert_eq!(shortcut_for(true, true, 0x54), Some("reopen"));
        assert_eq!(shortcut_for(true, false, 0x57), Some("close"));
        assert_eq!(shortcut_for(true, false, 0x09), Some("next"));
        assert_eq!(shortcut_for(true, true, 0x09), Some("prev"));
    }

    #[test]
    fn ignores_without_ctrl_or_other_keys() {
        assert_eq!(shortcut_for(false, false, 0x54), None);
        assert_eq!(shortcut_for(true, true, 0x57), None);
        assert_eq!(shortcut_for(true, false, 0x41), None);
    }
}
