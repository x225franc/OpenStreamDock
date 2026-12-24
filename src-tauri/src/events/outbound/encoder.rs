use super::{Coordinates, send_to_plugin};

use crate::shared::ActionContext;
use crate::store::profiles::{acquire_locks_mut, get_instance_mut};

use serde::Serialize;

#[derive(Serialize)]
struct DialRotatePayload {
	controller: &'static str,
	settings: serde_json::Value,
	coordinates: Coordinates,
	ticks: i16,
	pressed: bool,
}

#[derive(Serialize)]
struct DialRotateEvent {
	event: &'static str,
	action: String,
	context: ActionContext,
	device: String,
	payload: DialRotatePayload,
}

/// Stream Dock lets a knob change the page or the scene once per 100 ms at most (`triggerInterval`, one timer per knob): a fast
/// turn would otherwise skip past several pages in a row.
const TRIGGER_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

static LAST_TRIGGER: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<(String, u8), std::time::Instant>>> =
	std::sync::LazyLock::new(Default::default);

/// Whether this knob may trigger a page or scene change now; records the trigger when it may.
fn may_trigger(device: &str, index: u8) -> bool {
	let now = std::time::Instant::now();
	let mut last = LAST_TRIGGER.lock().unwrap();
	let key = (device.to_owned(), index);
	if matches!(last.get(&key), Some(at) if now.duration_since(*at) < TRIGGER_INTERVAL) {
		return false;
	}
	last.insert(key, now);
	true
}

pub async fn dial_rotate(device: &str, index: u8, ticks: i16) -> Result<(), anyhow::Error> {
	let mut locks = acquire_locks_mut().await;
	let selected_profile = locks.device_stores.get_selected_profile(device)?;
	let context = ActionContext {
		device: device.to_owned(),
		profile: selected_profile.to_owned(),
		controller: "Encoder".to_owned(),
		position: index,
		index: 0,
	};
	let Some(instance) = get_instance_mut(&context, &mut locks).await? else { return Ok(()) };

	if instance.action.uuid == crate::pages::CHANGE {
		let step = if ticks < 0 { -1 } else { 1 };
		let profile = context.profile.clone();
		drop(locks);
		if !may_trigger(device, index) {
			return Ok(());
		}
		return crate::pages::navigate(device, &profile, step).await;
	}
	if instance.action.uuid == crate::pages::SCENE_SHIFT {
		let step = if ticks < 0 { -1 } else { 1 };
		let profile = context.profile.clone();
		drop(locks);
		if !may_trigger(device, index) {
			return Ok(());
		}
		return crate::pages::scene_step(device, &profile, step).await;
	}

	if crate::pages::is_knob_parent(&instance.action.uuid) {
		let children = instance.children.clone().unwrap_or_default();
		let uuid = instance.action.uuid.clone();
		let index = instance.settings.get("Index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
		if children.is_empty() {
			return Ok(());
		}
		let step = if ticks < 0 { -1i64 } else { 1 };
		match uuid.as_str() {
			// Left runs the second child, right the third.
			crate::pages::ACTION_TRIGGER => {
				drop(locks);
				if let Some(child) = children.get(if step < 0 { 1 } else { 2 }) {
					super::keypad::perform_child(child).await?;
				}
			}
			// The selected child runs on rotation.
			crate::pages::KNOB_GROUP => {
				drop(locks);
				if let Some(child) = children.get(index % children.len()) {
					super::keypad::perform_child(child).await?;
				}
			}
			// Rotation moves the selection around the children; pressing runs the selected one.
			_ => {
				let next = (index as i64 + step).rem_euclid(children.len() as i64) as u64;
				if let Some(settings) = instance.settings.as_object_mut() {
					settings.insert("Index".to_owned(), next.into());
				} else {
					instance.settings = serde_json::json!({ "Index": next });
				}
				crate::store::profiles::mark_profile_stale(device, &mut locks).await?;
			}
		}
		return Ok(());
	}

	send_to_plugin(
		&instance.action.plugin,
		&DialRotateEvent {
			event: "dialRotate",
			action: instance.action.uuid.clone(),
			context: instance.context.clone(),
			device: instance.context.device.clone(),
			payload: DialRotatePayload {
				controller: "Encoder",
				settings: instance.settings.clone(),
				coordinates: Coordinates { row: 0, column: index },
				ticks,
				pressed: false,
			},
		},
	)
	.await
}

#[derive(Serialize)]
struct DialPressPayload {
	controller: &'static str,
	settings: serde_json::Value,
	coordinates: Coordinates,
}

#[derive(Serialize)]
struct DialPressEvent {
	event: &'static str,
	action: String,
	context: ActionContext,
	device: String,
	payload: DialPressPayload,
}

pub async fn dial_press(device: &str, event: &'static str, index: u8) -> Result<(), anyhow::Error> {
	let mut locks = acquire_locks_mut().await;
	let selected_profile = locks.device_stores.get_selected_profile(device)?;
	let context = ActionContext {
		device: device.to_owned(),
		profile: selected_profile.to_owned(),
		controller: "Encoder".to_owned(),
		position: index,
		index: 0,
	};
	let Some(instance) = get_instance_mut(&context, &mut locks).await? else { return Ok(()) };
	let _ = crate::frontend::instances::key_moved(crate::APP_HANDLE.get().unwrap(), context.into(), event == "dialDown").await;

	if crate::pages::is_knob_parent(&instance.action.uuid) {
		// The press is acted on when the knob is released.
		if event != "dialUp" {
			return Ok(());
		}
		let children = instance.children.clone().unwrap_or_default();
		if children.is_empty() {
			return Ok(());
		}
		let uuid = instance.action.uuid.clone();
		let index = instance.settings.get("Index").and_then(|v| v.as_u64()).unwrap_or(0) as usize % children.len();
		let target = match uuid.as_str() {
			crate::pages::ACTION_TRIGGER => Some(0),
			crate::pages::ACTION_WHEEL => Some(index),
			// A press moves the group on to the next child.
			_ => {
				let next = ((index + 1) % children.len()) as u64;
				if let Some(settings) = instance.settings.as_object_mut() {
					settings.insert("Index".to_owned(), next.into());
				} else {
					instance.settings = serde_json::json!({ "Index": next });
				}
				crate::store::profiles::mark_profile_stale(device, &mut locks).await?;
				None
			}
		};
		drop(locks);
		if let Some(child) = target.and_then(|i| children.get(i)) {
			super::keypad::perform_child(child).await?;
		}
		return Ok(());
	}

	send_to_plugin(
		&instance.action.plugin,
		&DialPressEvent {
			event,
			action: instance.action.uuid.clone(),
			context: instance.context.clone(),
			device: instance.context.device.clone(),
			payload: DialPressPayload {
				controller: "Encoder",
				settings: instance.settings.clone(),
				coordinates: Coordinates { row: 0, column: index },
			},
		},
	)
	.await
}

#[derive(Serialize)]
#[allow(non_snake_case)]
struct TouchTapPayload {
	controller: &'static str,
	settings: serde_json::Value,
	coordinates: Coordinates,
	tapPos: (u16, u16),
	hold: bool,
}

#[derive(Serialize)]
struct TouchTapEvent {
	event: &'static str,
	action: String,
	context: ActionContext,
	device: String,
	payload: TouchTapPayload,
}

pub async fn touch_tap(device: &str, index: u8, x: u16, y: u16, hold: bool) -> Result<(), anyhow::Error> {
	let mut locks = acquire_locks_mut().await;
	let selected_profile = locks.device_stores.get_selected_profile(device)?;
	let context = ActionContext {
		device: device.to_owned(),
		profile: selected_profile.to_owned(),
		controller: "Encoder".to_owned(),
		position: index,
		index: 0,
	};
	let Some(instance) = get_instance_mut(&context, &mut locks).await? else { return Ok(()) };

	send_to_plugin(
		&instance.action.plugin,
		&TouchTapEvent {
			event: "touchTap",
			action: instance.action.uuid.clone(),
			context: instance.context.clone(),
			device: instance.context.device.clone(),
			payload: TouchTapPayload {
				controller: "Encoder",
				settings: instance.settings.clone(),
				coordinates: Coordinates { row: 0, column: index },
				tapPos: (x, y),
				hold,
			},
		},
	)
	.await
}
