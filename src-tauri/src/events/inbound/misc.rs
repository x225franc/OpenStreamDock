use super::{ContextEvent, PayloadEvent};

use tauri::{Emitter, Manager};

use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct OpenUrlEvent {
	pub url: String,
}

pub async fn open_url(event: PayloadEvent<OpenUrlEvent>) -> Result<(), anyhow::Error> {
	log::debug!("Opening URL {}", event.payload.url);
	open::that_detached(event.payload.url)?;
	Ok(())
}

#[derive(Deserialize)]
pub struct LogMessageEvent {
	pub message: String,
}

pub async fn log_message(uuid: Option<&str>, mut event: PayloadEvent<LogMessageEvent>) -> Result<(), anyhow::Error> {
	if let Some(uuid) = uuid
		&& let Ok(manifest) = crate::plugins::manifest::read_manifest(&crate::shared::config_dir().join("plugins").join(uuid))
	{
		event.payload.message = format!("[{}] {}", manifest.name, event.payload.message);
	}
	log::info!("{}", event.payload.message.trim());
	Ok(())
}

pub async fn show_alert(event: ContextEvent) -> Result<(), anyhow::Error> {
	let app = crate::APP_HANDLE.get().unwrap();
	app.get_webview_window("main").unwrap().emit("show_alert", event.context)?;
	Ok(())
}

pub async fn show_ok(event: ContextEvent) -> Result<(), anyhow::Error> {
	let app = crate::APP_HANDLE.get().unwrap();
	app.get_webview_window("main").unwrap().emit("show_ok", event.context)?;
	Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SwitchProfileEvent {
	device: String,
	profile: String,
}

impl SwitchProfileEvent {
	pub fn new(device: String, profile: String) -> Self {
		Self { device, profile }
	}
}

pub async fn switch_profile(event: SwitchProfileEvent) -> Result<(), anyhow::Error> {
	let app_handle = crate::APP_HANDLE.get().unwrap();
	app_handle.get_webview_window("main").unwrap().emit("switch_profile", event)?;
	Ok(())
}

/// Stream Dock's `setBackground` / `stopBackground` (device-wide picture sent by a plugin).
#[derive(Deserialize)]
pub struct BackgroundPayload {
	#[serde(default)]
	pub image: String,
}

#[derive(Deserialize)]
pub struct BackgroundEvent {
	pub device: String,
	#[serde(default)]
	pub payload: Option<BackgroundPayload>,
}

pub async fn set_background(event: BackgroundEvent) -> Result<(), anyhow::Error> {
	if let Some(payload) = event.payload
		&& !payload.image.is_empty()
		&& event.device.starts_with("mb-")
	{
		crate::mirabox::set_background(&event.device, &payload.image).await?;
	}
	Ok(())
}

pub async fn stop_background(event: BackgroundEvent) -> Result<(), anyhow::Error> {
	if event.device.starts_with("mb-") {
		crate::mirabox::stop_background(&event.device).await;
	}
	Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DeviceBrightnessEvent {
	action: String,
	value: u8,
}

/// The brightness knob. The new value is worked out here, under the settings lock, and not in the window: the window used to receive
/// "increase by 10", add it to its own copy and send everything back, so turns were lost whenever it was hidden, busy or one turn behind.
pub async fn device_brightness(event: DeviceBrightnessEvent) -> Result<(), anyhow::Error> {
	let brightness = {
		let mut store = crate::store::SETTINGS_MUT.lock().await;
		let current = store.value.brightness as i32;
		let step = event.value as i32;
		let next = match event.action.as_str() {
			"increase" => current + step,
			"decrease" => current - step,
			_ => step,
		};
		let next = next.clamp(0, 100) as u8;
		store.value.brightness = next;
		store.save()?;
		next
	};
	crate::events::outbound::devices::set_brightness(brightness).await?;
	// The settings page, when it is open, only has to show the value.
	if let Some(window) = crate::APP_HANDLE.get().and_then(|handle| handle.get_webview_window("main")) {
		let _ = window.emit("brightness_changed", brightness);
	}
	Ok(())
}
