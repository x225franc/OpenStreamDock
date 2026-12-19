//! Non-spec OpenDeck-specific protocols are used in this file.

use openaction::*;

use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct SwitchProfileEvent {
	event: &'static str,
	device: String,
	profile: String,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct SwitchProfileSettings {
	device: Option<String>,
	profile: Option<String>,
	anticlockwise: Option<String>,
	clockwise: Option<String>,
}

/// The profiles OpenDeck has stored for a device, in the order of the profile list (a profile with pages appears once, under its name).
fn stored_profiles(device: &str) -> Vec<String> {
	let config = std::env::var_os("APPDATA")
		.or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
		.map(std::path::PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config")));
	let Some(config) = config else { return vec![] };
	let root = config.join("opendeck").join("profiles");
	let mut found = vec![];
	if let Ok(entries) = std::fs::read_dir(root.join(device)) {
		for entry in entries.flatten() {
			let path = entry.path();
			let name = if path.is_dir() {
				entry.file_name().to_string_lossy().into_owned()
			} else if path.extension().is_some_and(|extension| extension == "json") {
				path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
			} else {
				continue;
			};
			if !name.is_empty() {
				found.push(name);
			}
		}
	}
	found.sort_by_key(|name| name.to_lowercase());
	if let Ok(order) = std::fs::read_to_string(root.join(format!("{device}.order.json")))
		&& let Ok(order) = serde_json::from_str::<Vec<String>>(&order)
	{
		let mut ordered: Vec<String> = order.into_iter().filter(|name| found.contains(name)).collect();
		for name in found {
			if !ordered.contains(&name) {
				ordered.push(name);
			}
		}
		return ordered;
	}
	found
}

async fn panel_message() -> serde_json::Value {
	let devices = get_connected_devices().await;
	let profiles: serde_json::Map<String, serde_json::Value> =
		devices.keys().map(|device| (device.to_string(), serde_json::json!(stored_profiles(device)))).collect();
	serde_json::json!({
		"event": "updateDevices",
		"devices": devices.keys().collect::<Vec<_>>(),
		"profiles": profiles,
	})
}

/// Asks OpenDeck to show a profile. Nothing is sent when no profile is chosen: OpenDeck would create an empty one.
async fn switch(instance: &Instance, settings: &SwitchProfileSettings, profile: Option<&str>) -> OpenActionResult<()> {
	let profile = profile.unwrap_or("").trim();
	if profile.is_empty() {
		return Ok(());
	}
	send_arbitrary_json(SwitchProfileEvent {
		event: "switchProfile",
		device: settings.device.as_deref().filter(|device| !device.is_empty()).unwrap_or(&instance.device_id).to_owned(),
		profile: profile.to_owned(),
	})
	.await
}

pub struct SwitchProfileAction;
#[async_trait]
impl Action for SwitchProfileAction {
	const UUID: &'static str = "com.amansprojects.starterpack.switchprofile";
	type Settings = SwitchProfileSettings;

	async fn key_up(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		switch(instance, settings, settings.profile.as_deref()).await
	}

	async fn dial_up(
		&self,
		instance: &Instance,
		settings: &Self::Settings,
	) -> OpenActionResult<()> {
		self.key_up(instance, settings).await
	}

	async fn dial_rotate(
		&self,
		instance: &Instance,
		settings: &Self::Settings,
		ticks: i16,
		_pressed: bool,
	) -> OpenActionResult<()> {
		let profile = if ticks < 0 {
			&settings.anticlockwise
		} else {
			&settings.clockwise
		};
		switch(instance, settings, profile.as_deref()).await
	}

	async fn property_inspector_did_appear(
		&self,
		instance: &Instance,
		_settings: &Self::Settings,
	) -> OpenActionResult<()> {
		instance.send_to_property_inspector(panel_message().await).await
	}
}

pub(crate) async fn update_devices() -> OpenActionResult<()> {
	let message = panel_message().await;
	for instance in visible_instances(SwitchProfileAction::UUID).await {
		instance.send_to_property_inspector(message.clone()).await?;
	}
	Ok(())
}
