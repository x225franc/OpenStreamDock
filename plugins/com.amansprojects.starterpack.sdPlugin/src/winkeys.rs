//! Keyboard shortcuts sent with the Windows `SendInput` call, key by key with a short pause, as a keyboard would.
//!
//! The Windows shell shortcuts (Win+D, Win+P, Win+S...) and games are picky about synthetic keys: the generic simulator used for the
//! rest of the plugin sends press / click / release back to back and Windows ignores them. Two ways to send a key:
//! - by virtual key (`Hotkey`): what the application in front receives as a normal key press;
//! - by scan code (`Super Hotkeys`, "avoid game key blocking" in Stream Dock): the hardware code, which games reading the keyboard
//!   directly (DirectInput) also see.

/// Modifier names used in the shortcut settings, as virtual key codes.
pub const CONTROL: u16 = 0xA2;
pub const RCONTROL: u16 = 0xA3;
pub const SHIFT: u16 = 0xA0;
pub const RSHIFT: u16 = 0xA1;
pub const ALT: u16 = 0xA4;
pub const RALT: u16 = 0xA5;
pub const META: u16 = 0x5B;
pub const RMETA: u16 = 0x5C;

/// One key event: the key goes down (`up` false) or comes back up.
#[cfg(windows)]
pub fn key_event(vk: u16, up: bool, scan_codes: bool) {
	use windows::Win32::UI::Input::KeyboardAndMouse::{
		INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW,
		SendInput, VIRTUAL_KEY,
	};
	{
		let mapped = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC_EX) };
		// Keys of the extended block (right-hand modifiers, Windows keys, arrows, navigation keys) carry an 0xE0 prefix.
		let extended = mapped & 0xFF00 == 0xE000 || mapped & 0xFF00 == 0xE100 || matches!(vk, 0x5B | 0x5C | 0xA3 | 0xA5);
		let mut flags = KEYBD_EVENT_FLAGS(0);
		if up {
			flags |= KEYEVENTF_KEYUP;
		}
		if extended {
			flags |= KEYEVENTF_EXTENDEDKEY;
		}
		let (virtual_key, scan) = if scan_codes {
			flags |= KEYEVENTF_SCANCODE;
			(0, (mapped & 0xFF) as u16)
		} else {
			(vk, (mapped & 0xFF) as u16)
		};
		let input = INPUT {
			r#type: INPUT_KEYBOARD,
			Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(virtual_key), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
		};
		unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
	}
}

#[cfg(not(windows))]
pub fn key_event(_vk: u16, _up: bool, _scan_codes: bool) {}

/// Presses the modifiers, clicks the key, releases everything in reverse order.
#[cfg(windows)]
pub fn send_combo(modifiers: &[u16], key: Option<u16>, scan_codes: bool) {
	use std::{thread::sleep, time::Duration};
	let send = |vk: u16, up: bool| {
		key_event(vk, up, scan_codes);
		sleep(Duration::from_millis(12));
	};

	for &modifier in modifiers {
		send(modifier, false);
	}
	if let Some(key) = key {
		send(key, false);
		send(key, true);
	}
	for &modifier in modifiers.iter().rev() {
		send(modifier, true);
	}
}

#[cfg(not(windows))]
pub fn send_combo(_modifiers: &[u16], _key: Option<u16>, _scan_codes: bool) {
	log::warn!("Native shortcuts are only available on Windows");
}

/// Presses (`up` false) or releases the keys one after the other, the way a keyboard does, off the async runtime.
pub async fn press_keys(keys: Vec<u16>, up: bool, scan_codes: bool) {
	let _ = tokio::task::spawn_blocking(move || {
		for vk in keys {
			key_event(vk, up, scan_codes);
			std::thread::sleep(std::time::Duration::from_millis(12));
		}
	})
	.await;
}

/// `send_combo` off the async runtime (it sleeps between keys).
pub async fn send(modifiers: Vec<u16>, key: Option<u16>, scan_codes: bool) {
	if let Err(error) = tokio::task::spawn_blocking(move || send_combo(&modifiers, key, scan_codes)).await {
		log::warn!("Sending the shortcut failed: {error}");
	}
}

/// The text on the clipboard, if it holds text.
#[cfg(windows)]
pub fn clipboard_text() -> Option<String> {
	use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
	use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
	unsafe {
		OpenClipboard(None).ok()?;
		let mut text = None;
		if let Ok(handle) = GetClipboardData(13) {
			let hglobal = windows::Win32::Foundation::HGLOBAL(handle.0);
			let pointer = GlobalLock(hglobal) as *const u16;
			if !pointer.is_null() {
				let mut length = 0;
				while *pointer.add(length) != 0 {
					length += 1;
				}
				text = Some(String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length)));
				let _ = GlobalUnlock(hglobal);
			}
		}
		let _ = CloseClipboard();
		text
	}
}

/// Puts text on the clipboard (CF_UNICODETEXT).
#[cfg(windows)]
pub fn set_clipboard_text(text: &str) -> bool {
	use windows::Win32::Foundation::HANDLE;
	use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
	use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
	let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
	unsafe {
		if OpenClipboard(None).is_err() {
			return false;
		}
		let _ = EmptyClipboard();
		let mut done = false;
		if let Ok(hglobal) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
			let pointer = GlobalLock(hglobal) as *mut u16;
			if !pointer.is_null() {
				std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
				let _ = GlobalUnlock(hglobal);
				done = SetClipboardData(13, Some(HANDLE(hglobal.0))).is_ok();
			}
		}
		let _ = CloseClipboard();
		done
	}
}
