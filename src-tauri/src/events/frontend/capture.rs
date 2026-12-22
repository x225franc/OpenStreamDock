use super::Error;

use std::io::Cursor;
use std::sync::Mutex;

use base64::Engine;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, command};

static CAPTURE: Mutex<Option<String>> = Mutex::new(None);

fn capture_monitor(cursor: Option<(i32, i32)>) -> Result<(String, i32, i32, f32, u32, u32), anyhow::Error> {
	let monitors = xcap::Monitor::all()?;
	let monitor = cursor
		.and_then(|(x, y)| monitors.iter().find(|m| x >= m.x().unwrap_or(0) && x < m.x().unwrap_or(0) + m.width().unwrap_or(0) as i32 && y >= m.y().unwrap_or(0) && y < m.y().unwrap_or(0) + m.height().unwrap_or(0) as i32))
		.or_else(|| monitors.first())
		.ok_or_else(|| anyhow::anyhow!("no monitor found"))?;
	let image = monitor.capture_image()?;
	let (width, height) = (image.width(), image.height());
	let mut buffer = Cursor::new(Vec::new());
	PngEncoder::new_with_quality(&mut buffer, CompressionType::Fast, FilterType::NoFilter).write_image(image.as_raw(), width, height, ExtendedColorType::Rgba8)?;
	let encoded = base64::engine::general_purpose::STANDARD.encode(buffer.into_inner());
	Ok((format!("data:image/png;base64,{encoded}"), monitor.x()?, monitor.y()?, monitor.scale_factor()?, width, height))
}

#[command]
pub async fn start_screen_capture(app: AppHandle) -> Result<(), Error> {
	let cursor = app.cursor_position().ok().map(|p| (p.x as i32, p.y as i32));
	if let Some(main) = app.get_webview_window("main") {
		let _ = main.hide();
	}
	tokio::time::sleep(std::time::Duration::from_millis(300)).await;

	let result = tokio::task::spawn_blocking(move || capture_monitor(cursor)).await.map_err(|e| anyhow::anyhow!(e.to_string()))?;
	let (data, x, y, scale, width, height) = match result {
		Ok(v) => v,
		Err(error) => {
			if let Some(main) = app.get_webview_window("main") {
				let _ = main.show();
			}
			return Err(error.into());
		}
	};
	*CAPTURE.lock().unwrap() = Some(data);

	// The window is created hidden, then placed and sized in physical pixels once it exists. Giving a logical position and size to the
	// builder converts them with the scale of the screen the window happens to be created on (the one of the main window), which is not
	// the screen being captured on a PC with several screens or mixed scaling: the picture then did not line up with the cursor.
	let _ = scale;
	let window = WebviewWindowBuilder::new(&app, "capture", WebviewUrl::App("capture".into()))
		.decorations(false)
		.resizable(false)
		.always_on_top(true)
		.skip_taskbar(true)
		.shadow(false)
		.additional_browser_args(crate::shared::WEBVIEW_ARGS)
		.visible(false)
		.build()
		.map_err(|e| anyhow::anyhow!(e.to_string()))?;
	window.set_position(tauri::PhysicalPosition::new(x, y)).map_err(|e| anyhow::anyhow!(e.to_string()))?;
	window.set_size(tauri::PhysicalSize::new(width, height)).map_err(|e| anyhow::anyhow!(e.to_string()))?;
	window.show().map_err(|e| anyhow::anyhow!(e.to_string()))?;
	let _ = window.set_focus();
	Ok(())
}

#[command]
pub fn get_capture_image() -> Option<String> {
	CAPTURE.lock().unwrap().take()
}

#[command]
pub fn finish_capture(app: AppHandle, data: Option<String>) -> Result<(), Error> {
	if let Some(window) = app.get_webview_window("capture") {
		let _ = window.close();
	}
	if let Some(main) = app.get_webview_window("main") {
		let _ = main.show();
		let _ = main.set_focus();
		let _ = main.emit("capture_done", data);
	}
	Ok(())
}
