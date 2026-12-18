//! Page navigation for Stream Dock style multi-page profiles.
//!
//! A page set is a base profile name with sub-profiles `Name/Page N`. Behaviour mirrors Stream Dock:
//! next/previous wrap around, and a profile without pages has a single page.

use crate::events::inbound::misc::{SwitchProfileEvent, switch_profile};
use crate::store::profiles::get_device_profiles;

pub const PREVIOUS: &str = "com.hotspot.streamdock.page.previous";
pub const NEXT: &str = "com.hotspot.streamdock.page.next";
pub const CHANGE: &str = "com.hotspot.streamdock.page.change";

pub const SCENE_SHIFT: &str = "com.hotspot.streamdock.profile.rotate";

pub fn is_page_action(uuid: &str) -> bool {
	matches!(uuid, PREVIOUS | NEXT | CHANGE | SCENE_SHIFT)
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
	for id in get_device_profiles(device)? {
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
