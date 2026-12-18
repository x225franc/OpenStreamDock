//! System volume and media-control actions, designed for knobs (rotate / press) but also usable on keys.

use openaction::*;

use crate::input_simulation::execute_input;

async fn press(key: &str) -> OpenActionResult<()> {
	if let Err(error) = execute_input(Some(format!("[Key({key}, Click)]"))).await {
		log::warn!("Failed to send media key {key}: {error}");
	}
	Ok(())
}

/// Rotate: volume down / up. Press: mute toggle.
pub struct SystemVolumeAction;
#[async_trait]
impl Action for SystemVolumeAction {
	const UUID: &'static str = "com.amansprojects.starterpack.systemvolume";
	type Settings = serde_json::Value;

	async fn key_up(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		press("VolumeMute").await
	}

	async fn dial_up(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		press("VolumeMute").await
	}

	async fn dial_rotate(&self, _instance: &Instance, _settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		for _ in 0..ticks.unsigned_abs() {
			press(if ticks < 0 { "VolumeDown" } else { "VolumeUp" }).await?;
		}
		Ok(())
	}
}

/// Rotate: previous / next track. Press: play / pause.
pub struct MultimediaAction;
#[async_trait]
impl Action for MultimediaAction {
	const UUID: &'static str = "com.amansprojects.starterpack.multimedia";
	type Settings = serde_json::Value;

	async fn key_up(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		press("MediaPlayPause").await
	}

	async fn dial_up(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		press("MediaPlayPause").await
	}

	async fn dial_rotate(&self, _instance: &Instance, _settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		for _ in 0..ticks.unsigned_abs() {
			press(if ticks < 0 { "MediaPrevTrack" } else { "MediaNextTrack" }).await?;
		}
		Ok(())
	}
}
