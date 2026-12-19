//! The applications that have a window open right now, named the way the application watcher names the focused one
//! (the file description of the program, or its file name), so that a name picked here matches when that window is in front.

#[cfg(windows)]
pub fn list() -> Vec<String> {
	use std::ffi::OsString;
	use std::os::windows::ffi::{OsStrExt, OsStringExt};
	use std::path::Path;

	use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
	use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
	use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
	use windows_sys::Win32::UI::WindowsAndMessaging::{
		EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
	};

	unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> i32 {
		unsafe {
			let pids = &mut *(lparam as *mut Vec<u32>);
			if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() || GetWindowTextLengthW(hwnd) == 0 {
				return 1;
			}
			let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
			if style & WS_EX_TOOLWINDOW != 0 && style & WS_EX_APPWINDOW == 0 {
				return 1;
			}
			let mut pid = 0u32;
			GetWindowThreadProcessId(hwnd, &mut pid);
			if pid != 0 && !pids.contains(&pid) {
				pids.push(pid);
			}
			1
		}
	}

	fn wide(path: &Path) -> Vec<u16> {
		path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
	}

	fn process_path(pid: u32) -> Option<std::path::PathBuf> {
		unsafe {
			let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
			if handle.is_null() {
				return None;
			}
			let mut buffer = vec![0u16; 1024];
			let mut size = buffer.len() as u32;
			let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size);
			CloseHandle(handle);
			if ok == 0 {
				return None;
			}
			Some(OsString::from_wide(&buffer[..size as usize]).into())
		}
	}

	fn file_description(path: &Path) -> Option<String> {
		unsafe {
			let name = wide(path);
			let mut handle = 0u32;
			let size = GetFileVersionInfoSizeW(name.as_ptr(), &mut handle);
			if size == 0 {
				return None;
			}
			let mut data = vec![0u8; size as usize];
			if GetFileVersionInfoW(name.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
				return None;
			}
			let mut translation: *mut std::ffi::c_void = std::ptr::null_mut();
			let mut length = 0u32;
			let key: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
			if VerQueryValueW(data.as_ptr().cast(), key.as_ptr(), &mut translation, &mut length) == 0 || length < 4 {
				return None;
			}
			let codes = std::slice::from_raw_parts(translation as *const u16, 2);
			let query: Vec<u16> = format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription\0", codes[0], codes[1]).encode_utf16().collect();
			let mut text: *mut std::ffi::c_void = std::ptr::null_mut();
			let mut text_length = 0u32;
			if VerQueryValueW(data.as_ptr().cast(), query.as_ptr(), &mut text, &mut text_length) == 0 || text.is_null() || text_length == 0 {
				return None;
			}
			let slice = std::slice::from_raw_parts(text as *const u16, text_length as usize);
			let description = String::from_utf16_lossy(slice).trim_matches('\0').trim().to_owned();
			if description.is_empty() { None } else { Some(description) }
		}
	}

	let mut pids: Vec<u32> = vec![];
	unsafe {
		EnumWindows(Some(collect), &mut pids as *mut Vec<u32> as LPARAM);
	}

	let product = crate::shared::PRODUCT_NAME.to_lowercase();
	let mut names: Vec<String> = pids
		.into_iter()
		.filter_map(|pid| {
			let path = process_path(pid)?;
			let stem = path.file_stem()?.to_string_lossy().into_owned();
			Some(file_description(&path).unwrap_or(stem))
		})
		.filter(|name| {
			let lower = name.to_lowercase();
			!lower.starts_with(&product) && !lower.starts_with("opendeck") && lower != "application frame host" && lower != "applicationframehost"
		})
		.collect();
	names.sort_by_key(|name| name.to_lowercase());
	names.dedup();
	names
}

#[cfg(not(windows))]
pub fn list() -> Vec<String> {
	vec![]
}

#[cfg(test)]
mod tests {
	#[test]
	fn lists_each_application_once() {
		let names = super::list();
		println!("open applications: {names:?}");
		let mut sorted = names.clone();
		sorted.dedup();
		assert_eq!(names, sorted);
		assert!(names.iter().all(|name| !name.trim().is_empty()));
	}
}
