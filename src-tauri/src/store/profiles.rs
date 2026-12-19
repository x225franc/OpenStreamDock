use super::Store;

use crate::shared::{ActionInstance, DEVICES, DeviceInfo, Profile, config_dir, copy_dir, initialise_encoder_layout};

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;

use anyhow::{Context, anyhow};
use serde::{Deserialize, Serialize};
use tokio::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

pub struct ProfileStores {
	stores: HashMap<String, Store<Profile>>,
}

impl ProfileStores {
	fn canonical_id(device: &str, id: &str) -> String {
		if cfg!(target_os = "windows") {
			PathBuf::from(device).join(id.replace('/', "\\")).to_str().unwrap().to_owned()
		} else {
			PathBuf::from(device).join(id).to_str().unwrap().to_owned()
		}
	}

	pub fn get_profile_store(&self, device: &DeviceInfo, id: &str) -> Result<&Store<Profile>, anyhow::Error> {
		self.stores.get(&Self::canonical_id(&device.id, id)).ok_or_else(|| anyhow!("profile not found"))
	}

	pub async fn get_profile_store_mut(&mut self, device: &DeviceInfo, id: &str) -> Result<&mut Store<Profile>, anyhow::Error> {
		let canonical_id = Self::canonical_id(&device.id, id);
		if self.stores.contains_key(&canonical_id) {
			Ok(self.stores.get_mut(&canonical_id).unwrap())
		} else {
			let default = Profile {
				id: id.to_owned(),
				keys: Vec::new(),
				sliders: Vec::new(),
				infobars: Vec::new(),

				stale: false,
			};

			let mut store = Store::new(&canonical_id, &config_dir().join("profiles"), default).context(format!("Failed to create store for profile {}", canonical_id))?;
			store.value.keys.resize((device.rows * device.columns + device.touchpoints) as usize, None);
			store.value.sliders.resize(device.encoders as usize, None);
			store.value.infobars.resize(device.infobars as usize, None);

			let categories = crate::shared::CATEGORIES.read().await;
			let actions = categories.values().flat_map(|v| v.actions.iter()).collect::<Vec<_>>();
			let plugins_dir = config_dir().join("plugins");
			let registered = crate::events::registered_plugins().await;
			let keep_instance = |instance: &ActionInstance| -> bool {
				instance.action.plugin == "opendeck"
					|| (plugins_dir.join(&instance.action.plugin).exists() && (!registered.contains(&instance.action.plugin) || actions.iter().any(|v| v.uuid == instance.action.uuid)))
			};
			for slot in store.value.keys.iter_mut().chain(store.value.sliders.iter_mut()).chain(store.value.infobars.iter_mut()) {
				if let Some(instance) = slot {
					if !keep_instance(instance) {
						*slot = None;
					} else if let Some(children) = &mut instance.children {
						children.retain_mut(|child| keep_instance(child));
					}
				}
			}

			// We need to populate instances from a profile without encoders or without parsed layouts with them
			for instance in store.value.sliders.iter_mut().flatten() {
				// Populate encoder data using the manifest action if missing
				if instance.action.encoder.is_none()
					&& let Some(action) = actions.iter().find(|a| a.uuid == *instance.action.uuid)
				{
					instance.action.encoder = action.encoder.clone();
				}

				// Load encoder layout if not yet parsed
				let _ = initialise_encoder_layout(&mut instance.action, None);
			}

			store.save()?;

			self.stores.insert(canonical_id.clone(), store);
			Ok(self.stores.get_mut(&canonical_id).unwrap())
		}
	}

	pub fn remove_profile(&mut self, device: &str, id: &str) {
		self.stores.remove(&Self::canonical_id(device, id));
	}

	pub fn delete_profile(&mut self, device: &str, id: &str) {
		self.remove_profile(device, id);
		let config_dir = config_dir();
		#[cfg(target_os = "windows")]
		let id = &id.replace('/', "\\");
		let path = config_dir.join("profiles").join(device).join(format!("{id}.json"));
		let _ = fs::remove_file(&path);
		// This is safe as `remove_dir` errors if the directory is not empty.
		let _ = fs::remove_dir(path.parent().unwrap());
		let images_path = config_dir.join("images").join(device).join(id);
		let _ = fs::remove_dir_all(images_path);
	}

	pub async fn rename_profile(&mut self, device: &DeviceInfo, old_id: &str, new_id: &str, retain: bool) -> Result<(), anyhow::Error> {
		if !retain {
			// Remove from the store but don't delete the file
			self.remove_profile(&device.id, old_id);
		}

		move_profile_files(&config_dir(), &device.id, old_id, new_id, retain)?;

		// Reload the new profile
		self.get_profile_store_mut(device, new_id).await?;

		Ok(())
	}

	pub fn all_from_plugin(&self, plugin: &str) -> Vec<crate::shared::ActionContext> {
		let mut all = vec![];
		for store in self.stores.values() {
			for instance in store.value.keys.iter().chain(&store.value.sliders).chain(&store.value.infobars).flatten() {
				if instance.action.plugin == plugin {
					all.push(instance.context.clone());
				} else if let Some(children) = &instance.children {
					for child in children {
						if child.action.plugin == plugin {
							all.push(child.context.clone());
						}
					}
				}
			}
		}
		all
	}
}

#[derive(Serialize, Deserialize)]
pub struct DeviceConfig {
	pub selected_profile: String,
}

impl super::NotProfile for DeviceConfig {}

pub struct DeviceStores {
	stores: HashMap<String, Store<DeviceConfig>>,
}

impl DeviceStores {
	pub fn get_selected_profile(&mut self, device: &str) -> Result<String, anyhow::Error> {
		if !self.stores.contains_key(device) {
			let default = DeviceConfig {
				selected_profile: "Default".to_owned(),
			};

			let store = Store::new(device, &config_dir().join("profiles"), default).context(format!("Failed to create store for device config {}", device))?;
			store.save()?;

			self.stores.insert(device.to_owned(), store);
		}

		let from_store = &self.stores.get(device).unwrap().value.selected_profile;
		let all = get_device_profiles(device)?;
		if all.contains(from_store) { Ok(from_store.clone()) } else { Ok(all.first().unwrap().clone()) }
	}

	pub fn set_selected_profile(&mut self, device: &str, id: String) -> Result<(), anyhow::Error> {
		if self.stores.contains_key(device) {
			let store = self.stores.get_mut(device).unwrap();
			store.value.selected_profile = id;
			store.save()?;
		} else {
			let default = DeviceConfig { selected_profile: id };

			let store = Store::new(device, &config_dir().join("profiles"), default).context(format!("Failed to create store for device config {}", device))?;
			store.save()?;

			self.stores.insert(device.to_owned(), store);
		}
		Ok(())
	}
}

/// Moves (or copies, with `retain`) the files of a profile: its JSON and its images.
fn move_profile_files(config_dir: &std::path::Path, device_id: &str, old_id: &str, new_id: &str, retain: bool) -> Result<(), anyhow::Error> {
	// Construct old and new paths (handling Windows path separators)
	#[cfg(target_os = "windows")]
	let old_path_id = old_id.replace('/', "\\");
	#[cfg(not(target_os = "windows"))]
	let old_path_id = old_id;

	#[cfg(target_os = "windows")]
	let new_path_id = new_id.replace('/', "\\");
	#[cfg(not(target_os = "windows"))]
	let new_path_id = new_id;

	let old_path = config_dir.join("profiles").join(&device_id).join(format!("{}.json", old_path_id));
	let new_path = config_dir.join("profiles").join(&device_id).join(format!("{}.json", new_path_id));

	// Create parent directory for new path if it doesn't exist
	if let Some(parent) = new_path.parent() {
		fs::create_dir_all(parent)?;
	}

	// Rename the profile file
	if !retain {
		fs::rename(&old_path, &new_path)?;

		// Clean up empty old directory if profile was in a folder
		if let Some(parent) = old_path.parent() {
			// This is safe as `remove_dir` errors if the directory is not empty.
			let _ = fs::remove_dir(parent);
		}
	} else {
		fs::copy(&old_path, &new_path)?;
	}

	// Rename images directory if it exists
	let old_images_path = config_dir.join("images").join(&device_id).join(old_path_id);
	let new_images_path = config_dir.join("images").join(&device_id).join(new_path_id);

	if old_images_path.exists() && new_images_path.starts_with(&old_images_path) {
		// A profile "Name" becoming "Name/Page 1": the destination is inside the source, which a plain rename or copy cannot do.
		// The images go through a sibling folder instead.
		let staging = old_images_path.with_file_name(format!("{}.moving", old_images_path.file_name().unwrap_or_default().to_string_lossy()));
		let _ = fs::remove_dir_all(&staging);
		if retain {
			copy_dir(&old_images_path, &staging)?;
		} else {
			fs::rename(&old_images_path, &staging)?;
		}
		if let Some(parent) = new_images_path.parent() {
			fs::create_dir_all(parent)?;
		}
		fs::rename(&staging, &new_images_path)?;
	} else if old_images_path.exists() {
		if let Some(parent) = new_images_path.parent() {
			fs::create_dir_all(parent)?;
		}

		if !retain {
			fs::rename(&old_images_path, &new_images_path)?;

			// Clean up empty old images directory
			if let Some(parent) = old_images_path.parent() {
				// This is safe as `remove_dir` errors if the directory is not empty.
				let _ = fs::remove_dir(parent);
			}
		} else {
			copy_dir(&old_images_path, &new_images_path)?;
		}
	}

	Ok(())
}

pub fn get_device_profiles(device: &str) -> Result<Vec<String>, anyhow::Error> {
	let mut profiles: Vec<String> = vec![];

	let device_path = config_dir().join("profiles").join(device);
	fs::create_dir_all(&device_path)?;
	let entries = fs::read_dir(device_path)?;

	for entry in entries.flatten() {
		if entry.path().is_file() {
			let mut id = entry.file_name().to_string_lossy().into_owned();
			if id.ends_with(".json") {
				id.truncate(id.len() - 5);
			} else if id.ends_with(".json.bak") {
				id.truncate(id.len() - 9);
			} else if id.ends_with(".json.temp") {
				id.truncate(id.len() - 10);
			} else {
				continue;
			}
			profiles.push(id);
		} else if entry.path().is_dir() {
			let entries = fs::read_dir(entry.path())?;
			for subentry in entries.flatten() {
				if subentry.path().is_file() {
					let mut id = format!("{}/{}", entry.file_name().to_string_lossy(), subentry.file_name().to_string_lossy());
					if id.ends_with(".json") {
						id.truncate(id.len() - 5);
					} else if id.ends_with(".json.bak") {
						id.truncate(id.len() - 9);
					} else if id.ends_with(".json.temp") {
						id.truncate(id.len() - 10);
					} else {
						continue;
					}
					profiles.push(id);
				}
			}
		}
	}

	remove_blank_twins(&config_dir().join("profiles").join(device), &mut profiles);

	if profiles.is_empty() {
		profiles.push("Default".to_owned());
	}

	Ok(profiles)
}

/// True for a profile with nothing in it: no key, no knob, no info bar.
fn is_blank_profile(path: &std::path::Path) -> bool {
	let Ok(text) = fs::read_to_string(path) else { return false };
	let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
	let empty = |name: &str| value.get(name).and_then(|v| v.as_array()).is_none_or(|list| list.iter().all(|item| item.is_null()));
	empty("keys") && empty("sliders") && empty("infobars")
}

/// A profile "Name" and a folder "Name/" of pages cannot both be shown: the interface lists a profile by its name and the two would be the same row.
/// The only way they end up side by side is a stale selection that re-created an empty "Name", so a blank "Name" is removed.
/// A "Name" that has content is never touched.
fn remove_blank_twins(device_path: &std::path::Path, profiles: &mut Vec<String>) {
	let twins: Vec<String> = profiles
		.iter()
		.filter(|id| !id.contains('/') && profiles.iter().any(|other| other.starts_with(&format!("{id}/"))))
		.cloned()
		.collect();
	for id in twins {
		let file = device_path.join(format!("{id}.json"));
		if is_blank_profile(&file) && fs::remove_file(&file).is_ok() {
			log::warn!("Removed the empty profile \"{id}\": a profile with pages has the same name");
			profiles.retain(|other| *other != id);
		}
	}
}

/// Whether a profile may be created or renamed to `new`: a name cannot be both a profile and a folder of pages.
/// `old` is the profile being renamed, if any (turning "Name" into "Name/Page 1" is how a profile gets its pages).
pub fn name_conflicts(existing: &[String], old: Option<&str>, new: &str) -> bool {
	if existing.iter().any(|id| id == new) {
		return false; // an existing profile: the caller deals with it
	}
	// "Name" while the folder "Name/..." exists.
	if existing.iter().any(|id| id.starts_with(&format!("{new}/"))) {
		return true;
	}
	// "Name/..." while a profile "Name" exists, unless that profile is the one being moved into the folder.
	if let Some((folder, _)) = new.split_once('/') {
		return existing.iter().any(|id| id == folder) && old != Some(folder);
	}
	false
}

#[cfg(test)]
mod tests {
	use super::*;

	fn ids(list: &[&str]) -> Vec<String> {
		list.iter().map(|s| s.to_string()).collect()
	}

	#[test]
	fn a_profile_and_a_folder_cannot_share_a_name() {
		let existing = ids(&["test/Page 1", "test/Page 2", "solo", "X/Page 1"]);
		assert!(name_conflicts(&existing, None, "test"), "a profile named like a folder");
		assert!(name_conflicts(&existing, None, "solo/Page 1"), "pages for a name that is a plain profile");
		assert!(!name_conflicts(&existing, Some("solo"), "solo/Page 1"), "turning the profile itself into pages is allowed");
		assert!(!name_conflicts(&existing, None, "fresh"));
		assert!(!name_conflicts(&existing, None, "test/Page 3"), "a new page of a folder");
		assert!(!name_conflicts(&existing, None, "test/Page 1"), "an existing page is the caller's business");
	}

	fn scratch(name: &str) -> std::path::PathBuf {
		let dir = std::env::temp_dir().join(format!("osd-move-{name}-{}", std::process::id()));
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(&dir).unwrap();
		dir
	}

	fn put(path: std::path::PathBuf, text: &str) {
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}

	#[test]
	fn a_profile_with_images_becomes_its_first_page() {
		let config = scratch("topage");
		put(config.join("profiles/mb-A/test.json"), r#"{"keys":[1]}"#);
		put(config.join("images/mb-A/test/Keypad.0.0/0.png"), "icon");

		move_profile_files(&config, "mb-A", "test", "test/Page 1", false).unwrap();

		assert!(!config.join("profiles/mb-A/test.json").exists());
		assert_eq!(fs::read_to_string(config.join("profiles/mb-A/test/Page 1.json")).unwrap(), r#"{"keys":[1]}"#);
		assert_eq!(fs::read_to_string(config.join("images/mb-A/test/Page 1/Keypad.0.0/0.png")).unwrap(), "icon");
		assert!(!config.join("images/mb-A/test/Keypad.0.0").exists(), "nothing is left behind next to the page folder");
		assert!(!config.join("images/mb-A/test.moving").exists());
	}

	#[test]
	fn a_profile_can_be_copied_into_its_own_page_folder() {
		let config = scratch("copytopage");
		put(config.join("profiles/mb-A/test.json"), "{}");
		put(config.join("images/mb-A/test/Keypad.0.0/0.png"), "icon");

		move_profile_files(&config, "mb-A", "test", "test/Page 1", true).unwrap();

		assert!(config.join("profiles/mb-A/test.json").exists(), "the original stays");
		assert!(config.join("images/mb-A/test/Keypad.0.0/0.png").exists());
		assert!(config.join("images/mb-A/test/Page 1/Keypad.0.0/0.png").exists());
	}

	#[test]
	fn pages_and_profiles_move_with_their_images() {
		let config = scratch("plain");
		put(config.join("profiles/mb-A/A/Page 1.json"), "one");
		put(config.join("images/mb-A/A/Page 1/Keypad.0.0/0.png"), "icon");

		move_profile_files(&config, "mb-A", "A/Page 1", "B/Page 1", false).unwrap();
		assert!(config.join("profiles/mb-A/B/Page 1.json").exists());
		assert!(config.join("images/mb-A/B/Page 1/Keypad.0.0/0.png").exists());
		assert!(!config.join("profiles/mb-A/A").exists(), "the empty folder is cleaned up");

		move_profile_files(&config, "mb-A", "B/Page 1", "B/Page 2", true).unwrap();
		assert!(config.join("profiles/mb-A/B/Page 1.json").exists() && config.join("profiles/mb-A/B/Page 2.json").exists());
	}

	#[test]
	fn only_a_blank_twin_is_removed() {
		let dir = std::env::temp_dir().join(format!("osd-twins-{}", std::process::id()));
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(dir.join("test")).unwrap();
		fs::create_dir_all(dir.join("kept")).unwrap();
		let blank = r#"{"keys":[null,null],"sliders":[null],"infobars":[]}"#;
		let used = r#"{"keys":[null,{"action":{}}],"sliders":[null],"infobars":[]}"#;
		fs::write(dir.join("test.json"), blank).unwrap();
		fs::write(dir.join("test").join("Page 1.json"), used).unwrap();
		fs::write(dir.join("kept.json"), used).unwrap();
		fs::write(dir.join("kept").join("Page 1.json"), blank).unwrap();

		let mut profiles = ids(&["test", "test/Page 1", "kept", "kept/Page 1"]);
		remove_blank_twins(&dir, &mut profiles);

		assert!(!dir.join("test.json").exists());
		assert!(dir.join("kept.json").exists(), "a twin that has content is kept");
		assert_eq!(profiles, ids(&["test/Page 1", "kept", "kept/Page 1"]));
	}
}

/// A singleton object to contain all active Store instances that hold a profile.
pub static PROFILE_STORES: LazyLock<RwLock<ProfileStores>> = LazyLock::new(|| RwLock::new(ProfileStores { stores: HashMap::new() }));

/// A singleton object to manage Store instances for device configurations.
pub static DEVICE_STORES: LazyLock<RwLock<DeviceStores>> = LazyLock::new(|| RwLock::new(DeviceStores { stores: HashMap::new() }));

pub struct Locks<'a> {
	#[allow(dead_code)]
	pub device_stores: RwLockReadGuard<'a, DeviceStores>,
	pub profile_stores: RwLockReadGuard<'a, ProfileStores>,
}

pub async fn acquire_locks() -> Locks<'static> {
	let device_stores = DEVICE_STORES.read().await;
	let profile_stores = PROFILE_STORES.read().await;
	Locks { device_stores, profile_stores }
}

pub struct LocksMut<'a> {
	pub device_stores: RwLockWriteGuard<'a, DeviceStores>,
	pub profile_stores: RwLockWriteGuard<'a, ProfileStores>,
}

pub async fn acquire_locks_mut() -> LocksMut<'static> {
	let device_stores = DEVICE_STORES.write().await;
	let profile_stores = PROFILE_STORES.write().await;
	LocksMut { device_stores, profile_stores }
}

pub async fn get_slot<'a>(context: &crate::shared::Context, locks: &'a Locks<'_>) -> Result<&'a Option<crate::shared::ActionInstance>, anyhow::Error> {
	let device = DEVICES.get(&context.device).ok_or_else(|| anyhow!("device not found"))?;
	let store = locks.profile_stores.get_profile_store(&device, &context.profile)?;

	let configured = match &context.controller[..] {
		"Encoder" => store.value.sliders.get(context.position as usize).ok_or_else(|| anyhow!("index out of bounds"))?,
		"Infobar" => store.value.infobars.get(context.position as usize).ok_or_else(|| anyhow!("index out of bounds"))?,
		_ => store.value.keys.get(context.position as usize).ok_or_else(|| anyhow!("index out of bounds"))?,
	};

	Ok(configured)
}

pub async fn get_slot_mut<'a>(context: &crate::shared::Context, locks: &'a mut LocksMut<'_>) -> Result<&'a mut Option<crate::shared::ActionInstance>, anyhow::Error> {
	let device = DEVICES.get(&context.device).ok_or_else(|| anyhow!("device not found"))?;
	let store = locks.profile_stores.get_profile_store_mut(&device, &context.profile).await?;

	let configured = match &context.controller[..] {
		"Encoder" => store.value.sliders.get_mut(context.position as usize).ok_or_else(|| anyhow!("index out of bounds"))?,
		"Infobar" => store.value.infobars.get_mut(context.position as usize).ok_or_else(|| anyhow!("index out of bounds"))?,
		_ => store.value.keys.get_mut(context.position as usize).ok_or_else(|| anyhow!("index out of bounds"))?,
	};

	Ok(configured)
}

pub async fn get_instance<'a>(context: &crate::shared::ActionContext, locks: &'a Locks<'_>) -> Result<Option<&'a crate::shared::ActionInstance>, anyhow::Error> {
	let slot = get_slot(&(context.into()), locks).await?;
	if let Some(instance) = slot {
		if instance.context == *context {
			return Ok(Some(instance));
		} else if let Some(children) = &instance.children {
			for child in children {
				if child.context == *context {
					return Ok(Some(child));
				}
			}
		}
	}
	Ok(None)
}

pub async fn get_instance_mut<'a>(context: &crate::shared::ActionContext, locks: &'a mut LocksMut<'_>) -> Result<Option<&'a mut crate::shared::ActionInstance>, anyhow::Error> {
	let slot = get_slot_mut(&(context.into()), locks).await?;
	if let Some(instance) = slot {
		if instance.context == *context {
			return Ok(Some(instance));
		} else if let Some(children) = &mut instance.children {
			for child in children {
				if child.context == *context {
					return Ok(Some(child));
				}
			}
		}
	}
	Ok(None)
}

pub async fn mark_profile_stale(device_id: &str, locks: &mut LocksMut<'_>) -> Result<(), anyhow::Error> {
	let selected_profile = locks.device_stores.get_selected_profile(device_id)?;
	let device = DEVICES.get(device_id).ok_or_else(|| anyhow!("device not found"))?;
	let store = locks.profile_stores.get_profile_store_mut(&device, &selected_profile).await?;
	store.value.stale = true;
	Ok(())
}

pub async fn save_profile_now(device_id: &str, locks: &mut LocksMut<'_>) -> Result<(), anyhow::Error> {
	let selected_profile = locks.device_stores.get_selected_profile(device_id)?;
	let device = DEVICES.get(device_id).ok_or_else(|| anyhow!("device not found"))?;
	let store = locks.profile_stores.get_profile_store_mut(&device, &selected_profile).await?;

	store.save()?;
	store.value.stale = false;

	Ok(())
}

pub async fn flush_stale_profiles() -> Result<(), anyhow::Error> {
	let mut locks = acquire_locks_mut().await;
	for store in locks.profile_stores.stores.values_mut() {
		if store.value.stale {
			store.save()?;
			store.value.stale = false;
		}
	}
	Ok(())
}
