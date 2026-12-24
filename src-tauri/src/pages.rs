//! Page navigation for Stream Dock style multi-page profiles.
//!
//! A page set is a base profile name with sub-profiles `Name/Page N`. Behaviour mirrors Stream Dock:
//! next/previous wrap around, and a profile without pages has a single page.

use crate::events::inbound::misc::{SwitchProfileEvent, switch_profile};
use crate::store::profiles::get_device_profiles;

pub const PREVIOUS: &str = "com.hotspot.streamdock.page.previous";
pub const NEXT: &str = "com.hotspot.streamdock.page.next";
pub const CHANGE: &str = "com.hotspot.streamdock.page.change";
/// Go to page: the page number is the setting `PageIndex` (1 when unset), as in Stream Dock (`getPageIndex`).
pub const GOTO: &str = "com.hotspot.streamdock.page.goto";
/// Create Folder: opens a profile of its own (`ProfileUUID` in its settings). Go back returns to the profile named in its `Parent` setting.
pub const OPEN_CHILD: &str = "com.hotspot.streamdock.profile.openchild";
pub const BACK: &str = "com.hotspot.streamdock.profile.backtoparent";
/// Profiles created for folders are named like this and kept out of the profile list.
pub const FOLDER_PREFIX: &str = "__folder_";
/// Page Indicator: shows "page/total"; pressing it does nothing.
pub const INDICATOR: &str = "com.hotspot.streamdock.page.indicator";

/// Operation Flow's three knob actions: each holds a list of child actions, like Multi Action does for keys.
/// Stream Dock's carousel: the key rotates through its children every `StepTime` ms (1500 by default); a press runs the one shown.
pub const LUNBO: &str = "com.hotspot.streamdock.multiactions.LunBo";
/// A press runs one child picked at random.
pub const RANDOM: &str = "com.hotspot.streamdock.multiactions.random";
pub const TOGGLE: &str = "opendeck.toggleaction";

/// Parents whose children take turns (one per press) instead of all running: Toggle, LunBo and Random.
pub fn is_cycle_parent(uuid: &str) -> bool {
	matches!(uuid, TOGGLE | LUNBO | RANDOM)
}

/// Every parent that holds a list of child keys on a key (not a knob).
pub fn is_key_parent(uuid: &str) -> bool {
	uuid == "opendeck.multiaction" || is_cycle_parent(uuid)
}

pub const ACTION_TRIGGER: &str = "com.hotspot.streamdock.multiactions.ActionTrigger";
pub const ACTION_WHEEL: &str = "com.hotspot.streamdock.multiactions.ActionWheel";
pub const KNOB_GROUP: &str = "com.hotspot.streamdock.system.KnobOperatingGroup";

pub fn is_knob_parent(uuid: &str) -> bool {
	matches!(uuid, ACTION_TRIGGER | ACTION_WHEEL | KNOB_GROUP)
}

pub const SCENE_SHIFT: &str = "com.hotspot.streamdock.profile.rotate";

pub fn is_page_action(uuid: &str) -> bool {
	matches!(uuid, PREVIOUS | NEXT | CHANGE | GOTO | INDICATOR | SCENE_SHIFT | OPEN_CHILD | BACK)
}

fn split_page(profile: &str) -> (&str, Option<u32>) {
	if let Some((base, rest)) = profile.rsplit_once('/') {
		if let Some(n) = rest.strip_prefix("Page ").and_then(|n| n.parse().ok()) {
			return (base, Some(n));
		}
	}
	(profile, None)
}

/// Move `step` pages (wrapping) from `current`, returning the profile to select, if any.
pub fn target_profile(device: &str, current: &str, step: i32) -> Result<Option<String>, anyhow::Error> {
	let (base, _) = split_page(current);
	let mut pages: Vec<(u32, String)> = get_device_profiles(device)?
		.into_iter()
		.filter_map(|id| match split_page(&id) {
			(b, Some(n)) if b == base => Some((n, id)),
			_ => None,
		})
		.collect();
	pages.sort();
	if pages.len() < 2 {
		return Ok(None);
	}
	let index = pages.iter().position(|(_, id)| id == current).unwrap_or(0) as i32;
	let next = (index + step).rem_euclid(pages.len() as i32) as usize;
	Ok(Some(pages[next].1.clone()))
}

/// Go to the page with this number (1-based) of the profile `current` belongs to. A number that does not exist is ignored.
pub async fn goto_page(device: &str, current: &str, number: u32) -> Result<(), anyhow::Error> {
	let (base, _) = split_page(current);
	let target = format!("{base}/Page {number}");
	if target != current && get_device_profiles(device)?.iter().any(|id| *id == target) {
		switch_profile(SwitchProfileEvent::new(device.to_owned(), target)).await?;
	}
	Ok(())
}

async fn action_named(uuid: &str) -> Option<crate::shared::Action> {
	crate::shared::CATEGORIES.read().await.values().flat_map(|category| category.actions.iter()).find(|action| action.uuid == uuid).cloned()
}

/// Create Folder pressed: shows the folder's profile, created with a "Go back" key at the top left the first time.
pub async fn open_folder(context: &crate::shared::Context, instance_context: &crate::shared::ActionContext, settings: &serde_json::Value) -> Result<(), anyhow::Error> {
	let device = context.device.clone();
	let parent = context.profile.clone();
	let existing = settings.get("ProfileUUID").and_then(|v| v.as_str()).filter(|id| !id.is_empty()).map(str::to_owned);
	let child = match existing {
		Some(id) => id,
		None => {
			let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
			let id = format!("{FOLDER_PREFIX}{nanos:x}");
			let mut updated = settings.as_object().cloned().unwrap_or_default();
			updated.insert("ProfileUUID".to_owned(), serde_json::Value::String(id.clone()));
			crate::events::frontend::instances::set_instance_settings(instance_context.clone(), serde_json::Value::Object(updated))
				.await
				.map_err(|error| anyhow::anyhow!("{error}"))?;
			id
		}
	};
	switch_profile(SwitchProfileEvent::new(device.clone(), child.clone())).await?;

	// The window creates the profile when it selects it: the "Go back" key can only be put in once that has happened.
	let Some(back) = action_named(BACK).await else { return Ok(()) };
	let Some(app) = crate::APP_HANDLE.get().cloned() else { return Ok(()) };
	let slot = crate::shared::Context { device: device.clone(), profile: child.clone(), controller: "Keypad".to_owned(), position: 0 };
	for _ in 0..40 {
		tokio::time::sleep(std::time::Duration::from_millis(100)).await;
		let selected = {
			let mut locks = crate::store::profiles::acquire_locks_mut().await;
			locks.device_stores.get_selected_profile(&device).map(|profile| profile.to_owned()).ok()
		};
		if selected.as_deref() != Some(child.as_str()) {
			continue;
		}
		let empty = {
			let locks = crate::store::profiles::acquire_locks().await;
			crate::store::profiles::get_slot(&slot, &locks).await.map(|slot| slot.is_none()).unwrap_or(false)
		};
		if empty
			&& let Ok(Some(created)) = crate::events::frontend::instances::create_instance(app.clone(), back.clone(), slot.clone()).await
		{
			let _ = crate::events::frontend::instances::set_instance_settings(created.context.clone(), serde_json::json!({ "Parent": parent })).await;
		}
		break;
	}
	Ok(())
}

/// Go back pressed: shows the profile the folder was opened from.
pub async fn back_to_parent(device: &str, settings: &serde_json::Value) -> Result<(), anyhow::Error> {
	if let Some(parent) = settings.get("Parent").and_then(|v| v.as_str()).filter(|parent| !parent.is_empty()) {
		switch_profile(SwitchProfileEvent::new(device.to_owned(), parent.to_owned())).await?;
	}
	Ok(())
}

pub async fn navigate(device: &str, current: &str, step: i32) -> Result<(), anyhow::Error> {
	if let Some(profile) = target_profile(device, current, step)? {
		switch_profile(SwitchProfileEvent::new(device.to_owned(), profile)).await?;
	}
	Ok(())
}

fn natural_key(label: &str) -> Vec<(bool, u64, String)> {
	let mut key = Vec::new();
	let mut chars = label.chars().peekable();
	while let Some(&c) = chars.peek() {
		let digit = c.is_ascii_digit();
		let mut run = String::new();
		while let Some(&d) = chars.peek() {
			if d.is_ascii_digit() != digit {
				break;
			}
			run.push(d);
			chars.next();
		}
		key.push(if digit { (true, run.parse().unwrap_or(0), String::new()) } else { (false, 0, run.to_lowercase()) });
	}
	key
}

/// Scenes as listed in the sidebar: one entry per profile, pages collapsed, sorted naturally.
pub fn scenes(device: &str) -> Result<Vec<(String, String)>, anyhow::Error> {
	let mut by_label: std::collections::BTreeMap<String, Vec<(u32, String)>> = Default::default();
	for id in get_device_profiles(device)?.into_iter().filter(|id| !id.starts_with(FOLDER_PREFIX)) {
		let (base, page) = split_page(&id);
		by_label.entry(base.to_owned()).or_default().push((page.unwrap_or(1), id));
	}
	let mut scenes: Vec<(String, String)> = by_label
		.into_iter()
		.map(|(label, mut pages)| {
			pages.sort();
			(label, pages[0].1.clone())
		})
		.collect();
	scenes.sort_by_key(|(label, _)| natural_key(label));
	Ok(scenes)
}

/// Moves `step` scenes along the sidebar order (a knob turned on a Scene Shift action).
pub async fn scene_step(device: &str, current: &str, step: i32) -> Result<(), anyhow::Error> {
	let scenes = scenes(device)?;
	if scenes.len() < 2 {
		return Ok(());
	}
	let (base, _) = split_page(current);
	let index = scenes.iter().position(|(label, _)| label == base).unwrap_or(0) as i32;
	switch_profile(SwitchProfileEvent::new(device.to_owned(), scenes[(index + step).rem_euclid(scenes.len() as i32) as usize].1.clone())).await
}

/// Scene Shift: "NextScene" / "PreviousScene" cycle through the scenes, anything else names a profile.
pub async fn scene_shift(device: &str, current: &str, settings: &serde_json::Value) -> Result<(), anyhow::Error> {
	let target = settings.get("profile").and_then(|v| v.as_str()).unwrap_or_default();
	let profile = match target {
		"" | "NextScene" | "PreviousScene" => {
			let scenes = scenes(device)?;
			if scenes.len() < 2 {
				return Ok(());
			}
			let (base, _) = split_page(current);
			let index = scenes.iter().position(|(label, _)| label == base).unwrap_or(0) as i32;
			let step = if target == "PreviousScene" { -1 } else { 1 };
			scenes[(index + step).rem_euclid(scenes.len() as i32) as usize].1.clone()
		}
		id if get_device_profiles(device)?.iter().any(|p| p == id) => id.to_owned(),
		_ => return Ok(()),
	};
	switch_profile(SwitchProfileEvent::new(device.to_owned(), profile)).await
}
