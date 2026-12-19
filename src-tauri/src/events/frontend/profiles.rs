use super::Error;

use crate::shared::DEVICES;
use crate::store::profiles::{PROFILE_STORES, acquire_locks_mut, get_device_profiles, save_profile_now};

use tauri::{AppHandle, Emitter, Manager, command};

/// The order Stream Dock's sidebar showed the profiles in, saved by the importer next to the device's profiles. Empty when there is none.
#[command]
pub fn get_profile_order(device: &str) -> Vec<String> {
	let path = crate::shared::config_dir().join("profiles").join(format!("{device}.order.json"));
	std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

#[command]
pub fn get_profiles(device: &str) -> Result<Vec<String>, Error> {
	Ok(get_device_profiles(device)?)
}

#[command]
pub async fn get_selected_profile(device: String) -> Result<crate::shared::Profile, Error> {
	let mut locks = acquire_locks_mut().await;
	if !DEVICES.contains_key(&device) {
		return Err(Error::new(format!("device {device} not found")));
	}

	let mut selected_profile = locks.device_stores.get_selected_profile(&device)?;
	// A selection can outlive its profile (renamed, turned into pages, deleted by hand): go to the closest profile that still exists
	// instead of silently creating an empty profile with the old name next to the real ones.
	if let Ok(existing) = get_device_profiles(&device)
		&& !existing.is_empty()
		&& !existing.contains(&selected_profile)
	{
		let fallback = existing
			.iter()
			.find(|id| **id == format!("{selected_profile}/Page 1"))
			.or_else(|| existing.iter().find(|id| id.starts_with(&format!("{selected_profile}/"))))
			.unwrap_or(&existing[0])
			.clone();
		log::warn!("Profile {selected_profile} of {device} no longer exists, using {fallback}");
		locks.device_stores.set_selected_profile(&device, fallback.clone())?;
		selected_profile = fallback;
	}
	let profile = locks.profile_stores.get_profile_store(&DEVICES.get(&device).unwrap(), &selected_profile)?;

	Ok(profile.value.clone())
}

#[allow(clippy::flat_map_identity)]
#[command]
pub async fn set_selected_profile(device: String, id: String) -> Result<(), Error> {
	let mut locks = acquire_locks_mut().await;
	if !DEVICES.contains_key(&device) {
		return Err(Error::new(format!("device {device} not found")));
	}

	// A new name may not collide with an existing profile or folder of pages.
	if let Ok(existing) = get_device_profiles(&device)
		&& crate::store::profiles::name_conflicts(&existing, None, &id)
	{
		return Err(Error::new(format!("\"{id}\" clashes with an existing profile or its pages")));
	}

	// If a profile save is pending for this device, save it immediately to prevent losing profile data
	if let Err(error) = save_profile_now(&device, &mut locks).await {
		log::error!("Failed to save profile for device {device}: {error}");
	}

	let selected_profile = locks.device_stores.get_selected_profile(&device)?;

	if selected_profile != id {
		let old_profile = &locks.profile_stores.get_profile_store(&DEVICES.get(&device).unwrap(), &selected_profile)?.value;
		for instance in old_profile
			.keys
			.iter()
			.flatten()
			.chain(&mut old_profile.sliders.iter().flatten())
			.chain(&mut old_profile.infobars.iter().flatten())
		{
			if !matches!(instance.action.uuid.as_str(), "opendeck.multiaction" | "opendeck.toggleaction") {
				let _ = crate::events::outbound::will_appear::will_disappear(instance, false).await;
			} else {
				for child in instance.children.as_ref().unwrap() {
					let _ = crate::events::outbound::will_appear::will_disappear(child, false).await;
				}
			}
		}
		let _ = crate::events::outbound::devices::clear_screen(device.clone()).await;
	}

	// We must use the mutable version of get_profile_store in order to create the store if it does not exist.
	let store = locks.profile_stores.get_profile_store_mut(&DEVICES.get(&device).unwrap(), &id).await?;
	let new_profile = &store.value;
	for instance in new_profile
		.keys
		.iter()
		.flatten()
		.chain(&mut new_profile.sliders.iter().flatten())
		.chain(&mut new_profile.infobars.iter().flatten())
	{
		if !matches!(instance.action.uuid.as_str(), "opendeck.multiaction" | "opendeck.toggleaction") {
			let _ = crate::events::outbound::will_appear::will_appear(instance).await;
		} else {
			for child in instance.children.as_ref().unwrap() {
				let _ = crate::events::outbound::will_appear::will_appear(child).await;
			}
		}
	}
	store.save()?;

	locks.device_stores.set_selected_profile(&device, id)?;

	Ok(())
}

#[command]
pub async fn delete_profile(device: String, profile: String) {
	let mut profile_stores = PROFILE_STORES.write().await;
	profile_stores.delete_profile(&device, &profile);
}

/// Replace the contents of `target` with a copy of `source` (Stream Dock's "Page paste").
#[command]
pub async fn replace_profile(device: String, source: String, target: String) -> Result<(), Error> {
	let _ = crate::store::profiles::flush_stale_profiles().await;
	let mut locks = acquire_locks_mut().await;
	let Some(info) = DEVICES.get(&device) else {
		return Err(Error::new(format!("device {device} not found")));
	};
	locks.profile_stores.rename_profile(&info, &source, &target, true).await?;
	locks.profile_stores.remove_profile(&device, &target);
	Ok(())
}

#[command]
pub async fn rename_profile(device: String, old_id: String, new_id: String, retain: bool) -> Result<(), Error> {
	let mut locks = acquire_locks_mut().await;
	if !DEVICES.contains_key(&device) {
		return Err(Error::new(format!("device {device} not found")));
	}

	if let Ok(existing) = get_device_profiles(&device)
		&& crate::store::profiles::name_conflicts(&existing, Some(&old_id), &new_id)
	{
		return Err(Error::new(format!("\"{new_id}\" clashes with an existing profile or its pages")));
	}

	// Renaming the profile the device is showing must move the device's selection along, or it would point at a name that no longer exists.
	let was_selected = !retain && locks.device_stores.get_selected_profile(&device).ok().as_deref() == Some(old_id.as_str());
	locks.profile_stores.rename_profile(&DEVICES.get(&device).unwrap(), &old_id, &new_id, retain).await?;
	if was_selected {
		locks.device_stores.set_selected_profile(&device, new_id.clone())?;
	}

	Ok(())
}

pub async fn rerender_images(app: &AppHandle) -> Result<(), anyhow::Error> {
	let window = app.get_webview_window("main").unwrap();
	window.emit("rerender_images", ())?;
	Ok(())
}
