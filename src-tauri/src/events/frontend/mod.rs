pub mod capture;
pub mod instances;
pub mod plugins;
pub mod profiles;
pub mod property_inspector;
pub mod settings;

use crate::shared::{CATEGORIES, Category, DEVICES, DeviceInfo};

use std::collections::HashMap;

use font_loader::system_fonts;
use tauri::{Emitter, Manager, command};

#[derive(Debug, serde_with::SerializeDisplay, serde::Deserialize)]
pub struct Error {
	pub description: String,
}

impl std::fmt::Display for Error {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.description)
	}
}
impl std::error::Error for Error {}

impl Error {
	fn new(description: String) -> Self {
		log::error!("{}", description);
		Self { description }
	}
}

impl From<serde_json::Error> for Error {
	fn from(error: serde_json::Error) -> Self {
		Self::new(error.to_string())
	}
}

impl From<std::io::Error> for Error {
	fn from(error: std::io::Error) -> Self {
		Self::new(error.to_string())
	}
}

impl From<anyhow::Error> for Error {
	fn from(error: anyhow::Error) -> Self {
		Self::new(error.to_string())
	}
}

#[command]
pub async fn restart(app: tauri::AppHandle) {
	crate::shared::restart(&app);
}

#[command]
pub async fn get_devices() -> dashmap::DashMap<String, DeviceInfo> {
	DEVICES.clone()
}

pub async fn update_devices() {
	let app = crate::APP_HANDLE.get().unwrap();
	let _ = app.get_webview_window("main").unwrap().emit("devices", DEVICES.clone());
}

#[command]
pub async fn get_port_base() -> u16 {
	*crate::plugins::PORT_BASE
}

#[command]
pub async fn get_categories() -> HashMap<String, Category> {
	regroup(CATEGORIES.read().await.clone())
}

/// Which group an action belongs to, by id. Toolbox and Operation Flow mirror Stream Dock's groups; everything else that belongs to
/// the application itself (pages, scenes, brightness and OpenDeck's own extras) lives in the single OpenStreamDock group, so there
/// is never a separate "Stream Dock" group next to it. Actions that are not listed stay in the group of their plugin.
fn group_of(uuid: &str) -> Option<&'static str> {
	Some(match uuid {
		"com.hotspot.streamdock.profile.rotate"
		| "com.hotspot.streamdock.page.previous"
		| "com.hotspot.streamdock.page.next"
		| "com.hotspot.streamdock.page.change"
		| "com.hotspot.streamdock.page.goto"
		| "com.hotspot.streamdock.page.indicator"
		| "com.hotspot.streamdock.device.devsleep"
		| "com.hotspot.streamdock.profile.openchild"
		| "com.hotspot.streamdock.profile.backtoparent"
		| "com.amansprojects.starterpack.devicebrightness"
		| "com.amansprojects.starterpack.runcommand"
		| "com.amansprojects.starterpack.openurl"
		| "com.amansprojects.starterpack.inputsimulation"
		| "com.amansprojects.starterpack.switchprofile" => crate::shared::PRODUCT_NAME,
		"com.hotspot.streamdock.hotkey.browser.back"
		| "com.hotspot.streamdock.hotkey.browser.forward"
		| "com.hotspot.streamdock.hotkey.browser.refresh"
		| "com.hotspot.streamdock.hotkey.browser.collect"
		| "com.hotspot.streamdock.system.hotkey"
		| "com.hotspot.streamdock.system.hotkeySwitch"
		| "com.hotspot.streamdock.system.super.hotkey"
		| "com.hotspot.streamdock.mouse.event"
		| "com.hotspot.streamdock.system.text"
		| "com.hotspot.streamdock.system.website"
		| "com.hotspot.streamdock.system.open"
		| "com.hotspot.streamdock.system.password"
		| "com.hotspot.streamdock.system.close"
		| "com.amansprojects.starterpack.multimedia"
		| "com.amansprojects.starterpack.systemvolume" => "Toolbox",
		// Stream Dock's "Quick Control" and "Quick Tool" actions are part of Toolbox here.
		uuid if uuid.starts_with("com.hotspot.streamdock.quicktool.")
			|| uuid.starts_with("com.hotspot.streamdock.quickcontrol.")
			|| uuid.starts_with("com.hotspot.streamdock.hotkey.quicktool.")
			|| uuid.starts_with("com.hotspot.streamdock.hotkey.quickcontrol.") =>
		{
			"Toolbox"
		}
		"opendeck.multiaction" | "opendeck.toggleaction" | "com.hotspot.streamdock.multiactions.LunBo" | "com.hotspot.streamdock.multiactions.random" | "com.hotspot.streamdock.multiactions.delay" | "com.hotspot.streamdock.multiactions.ActionTrigger" | "com.hotspot.streamdock.multiactions.ActionWheel" | "com.hotspot.streamdock.system.KnobOperatingGroup" => "Operation Flow",
		"com.hotspot.streamdock.soundboard.playaudio" | "com.hotspot.streamdock.soundboard.stopaudioplay" => "Audio Player",
		_ => return None,
	})
}

fn regroup(categories: HashMap<String, Category>) -> HashMap<String, Category> {
	let mut result: HashMap<String, Category> = HashMap::new();
	for (name, category) in categories {
		for action in category.actions {
			let target = group_of(&action.uuid).map(str::to_owned).unwrap_or_else(|| name.clone());
			result.entry(target).or_insert_with(|| Category { icon: category.icon.clone(), actions: vec![] }).actions.push(action);
		}
	}
	// Each of the application's own groups has its own icon, so that they cannot be mistaken for one another.
	for (name, icon) in [("Toolbox", "opendeck/groups/toolbox.png"), ("Operation Flow", "opendeck/groups/operationflow.png"), ("Audio Player", "opendeck/groups/audioplayer.png"), (crate::shared::PRODUCT_NAME, "opendeck/groups/openstreamdock.png")] {
		if let Some(category) = result.get_mut(name) {
			category.icon = Some(icon.to_owned());
		}
	}
	result
}

#[command]
pub async fn get_localisations(locale: &str) -> Result<HashMap<String, serde_json::Value>, Error> {
	let mut localisations: HashMap<String, serde_json::Value> = HashMap::new();

	let mut entries = match tokio::fs::read_dir(&crate::shared::config_dir().join("plugins")).await {
		Ok(entries) => entries,
		Err(error) => return Err(anyhow::Error::from(error).into()),
	};

	while let Ok(Some(entry)) = entries.next_entry().await {
		if let Ok(Some(path)) = crate::plugins::resolve_plugin_entry(&entry.path()) {
			let Ok(locale) = tokio::fs::read(path.join(format!("{locale}.json"))).await else { continue };
			let Ok(locale): Result<serde_json::Value, _> = serde_json::from_slice(&locale) else {
				continue;
			};
			localisations.insert(path.file_name().unwrap().to_str().unwrap().to_owned(), locale);
		}
	}

	Ok(localisations)
}

#[command]
pub async fn get_applications() -> Vec<String> {
	crate::application_watcher::APPLICATIONS.read().await.clone()
}

/// The applications that have a window open right now.
#[command]
pub async fn get_open_applications() -> Vec<String> {
	tokio::task::spawn_blocking(crate::open_apps::list).await.unwrap_or_default()
}

#[command]
pub fn set_application_manager_open(open: bool) {
	crate::application_watcher::APPLICATION_MANAGER_OPEN.store(open, std::sync::atomic::Ordering::Relaxed);
}

#[command]
pub async fn get_application_profiles() -> crate::application_watcher::ApplicationProfiles {
	crate::application_watcher::APPLICATION_PROFILES.read().await.value.clone()
}

#[command]
pub async fn set_application_profiles(value: crate::application_watcher::ApplicationProfiles) -> Result<(), Error> {
	let mut store = crate::application_watcher::APPLICATION_PROFILES.write().await;
	store.value = value;
	Ok(store.save()?)
}

#[command]
pub fn get_fonts() -> Vec<String> {
	system_fonts::query_all()
}
