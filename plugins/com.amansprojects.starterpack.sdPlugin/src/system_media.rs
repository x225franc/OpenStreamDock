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

/// Stream Dock's media operations, in the order of its `actionIdx` setting (read from `SDActionCanvasLabel::performAction`:
/// 0 previous, 1 play/pause, 2 next, 3 stop, 4 mute, 5 volume up, 6 volume down).
const OPERATIONS: [&str; 7] = ["MediaPrevTrack", "MediaPlayPause", "MediaNextTrack", "MediaStop", "VolumeMute", "VolumeUp", "VolumeDown"];

#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
#[serde(default)]
pub struct MultimediaSettings {
	#[serde(rename = "actionIdx")]
	operation: usize,
}

/// Press: the chosen operation. Knob: turning sends previous / next track.
pub struct MultimediaAction;
#[async_trait]
impl Action for MultimediaAction {
	const UUID: &'static str = "com.amansprojects.starterpack.multimedia";
	type Settings = MultimediaSettings;

	async fn key_up(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		press(OPERATIONS.get(settings.operation).copied().unwrap_or("MediaPlayPause")).await
	}

	async fn dial_up(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		self.key_up(instance, settings).await
	}

	async fn dial_rotate(&self, _instance: &Instance, _settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		// One track per report: the knob compensation makes a report count for several turns, which is right for a volume or a
		// brightness but would skip several tracks at once.
		press(if ticks < 0 { "MediaPrevTrack" } else { "MediaNextTrack" }).await
	}
}
