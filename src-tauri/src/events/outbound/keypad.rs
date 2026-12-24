use super::{GenericInstancePayload, send_to_plugin};

use crate::events::frontend::instances::{key_moved, update_state};
use crate::shared::{ActionContext, Context};
use crate::store::profiles::{acquire_locks_mut, get_slot_mut, mark_profile_stale};

use std::sync::LazyLock;
use std::time::Duration;

use dashmap::DashMap;
use serde::Serialize;

static KEY_DOWN_TARGETS: LazyLock<DashMap<(String, u8), Context>> = LazyLock::new(DashMap::new);

#[derive(Serialize)]
struct KeyEvent {
	event: &'static str,
	action: String,
	context: ActionContext,
	device: String,
	payload: GenericInstancePayload,
}

/// A number in `0..n`, good enough to pick one of a few actions (no need for a random-number crate).
fn random_below(n: usize) -> usize {
	use std::sync::atomic::{AtomicU64, Ordering};
	static COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
	let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
	let mut x = nanos ^ COUNTER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
	x ^= x >> 33;
	x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
	x ^= x >> 33;
	(x % n.max(1) as u64) as usize
}

/// Runs a child action once, as a press of a key (what Stream Dock's `performAction` does for each child of a knob action).
pub async fn perform_child(child: &crate::shared::ActionInstance) -> Result<(), anyhow::Error> {
	if child.action.uuid == "com.hotspot.streamdock.multiactions.delay" {
		let wait = child.settings.get("delay").and_then(|v| v.as_u64()).unwrap_or(500);
		tokio::time::sleep(Duration::from_millis(wait)).await;
		return Ok(());
	}
	for event in ["keyDown", "keyUp"] {
		send_to_plugin(
			&child.action.plugin,
			&KeyEvent {
				event,
				action: child.action.uuid.clone(),
				context: child.context.clone(),
				device: child.context.device.clone(),
				payload: GenericInstancePayload::new(child),
			},
		)
		.await?;
		if event == "keyDown" {
			tokio::time::sleep(Duration::from_millis(60)).await;
		}
	}
	Ok(())
}

/// Runs every step of a Multi Action once, then flips the two-state children (as a normal press would).
async fn run_multiaction_once(device: &str, context: &Context, children: &[crate::shared::ActionInstance], delays: &[u64]) -> Result<(), anyhow::Error> {
	for (i, child) in children.iter().enumerate() {
		// Stream Dock's Delay step only waits; it has nothing to send.
		if child.action.uuid == "com.hotspot.streamdock.multiactions.delay" {
			let wait = child.settings.get("delay").and_then(|v| v.as_u64()).unwrap_or(500);
			tokio::time::sleep(Duration::from_millis(wait)).await;
			continue;
		}
		send_to_plugin(
			&child.action.plugin,
			&KeyEvent {
				event: "keyDown",
				action: child.action.uuid.clone(),
				context: child.context.clone(),
				device: child.context.device.clone(),
				payload: GenericInstancePayload::new(child),
			},
		)
		.await?;

		tokio::time::sleep(Duration::from_millis(100)).await;

		send_to_plugin(
			&child.action.plugin,
			&KeyEvent {
				event: "keyUp",
				action: child.action.uuid.clone(),
				context: child.context.clone(),
				device: child.context.device.clone(),
				payload: GenericInstancePayload::new(child),
			},
		)
		.await?;

		let delay = delays.get(i).copied().unwrap_or(100);
		if delay > 0 {
			tokio::time::sleep(Duration::from_millis(delay)).await;
		}
	}

	let mut locks = acquire_locks_mut().await;

	if let Some(instance) = get_slot_mut(&context, &mut locks).await?
		&& let Some(children) = &mut instance.children
	{
		for child in &mut *children {
			if child.states.len() == 2 && !child.action.disable_automatic_states {
				child.current_state = (child.current_state + 1) % (child.states.len() as u16);
			}
		}

		for child in children.iter().map(|x| x.context.clone()).collect::<Vec<_>>() {
			let _ = update_state(crate::APP_HANDLE.get().unwrap(), child, &mut locks).await;
		}
	}

	let mut locks = acquire_locks_mut().await;
	mark_profile_stale(device, &mut locks).await?;
	Ok(())
}

/// The loops that are running, by key: pressing the key again stops its loop (Stream Dock's `stopMultiThreadControlList`).
static LOOPS: LazyLock<DashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>> = LazyLock::new(DashMap::new);

pub async fn key_down(device: &str, key: u8) -> Result<(), anyhow::Error> {
	let mut locks = acquire_locks_mut().await;
	let selected_profile = locks.device_stores.get_selected_profile(device)?;
	let context = Context {
		device: device.to_owned(),
		profile: selected_profile.to_owned(),
		controller: "Keypad".to_owned(),
		position: key,
	};

	let _ = key_moved(crate::APP_HANDLE.get().unwrap(), context.clone(), true).await;
	KEY_DOWN_TARGETS.insert((device.to_owned(), key), context.clone());

	let Some(instance) = get_slot_mut(&context, &mut locks).await? else { return Ok(()) };
	if instance.action.uuid == "opendeck.multiaction" {
		let children = instance.children.clone().unwrap_or_default();
		let delays: Vec<u64> = instance
			.settings
			.get("delays")
			.and_then(|v| v.as_array())
			.map(|arr| arr.iter().filter_map(|v| v.as_u64()).collect())
			.unwrap_or_default();

		// Stream Dock's cycle options: "Open loop" repeats the steps, "Number of cycles" limits the repetitions (0 = until the key is
		// pressed again) and "Loop delay" waits between two cycles. A loop also ends when another page or profile is shown.
		let cycle = instance.settings.get("cycle").and_then(|v| v.as_bool()).unwrap_or(false);
		let cycle_number = instance.settings.get("cycleNumber").and_then(|v| v.as_u64()).unwrap_or(0);
		let cycle_delay = instance.settings.get("cycleDelay").and_then(|v| v.as_u64()).unwrap_or(500);
		let loop_key = format!("{}|{}|{}", context.device, context.profile, context.position);

		drop(locks);

		if cycle {
			if let Some((_, running)) = LOOPS.remove(&loop_key) {
				running.store(false, std::sync::atomic::Ordering::SeqCst);
				return Ok(());
			}
			let running = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
			LOOPS.insert(loop_key.clone(), running.clone());
			let (device, context) = (device.to_owned(), context.clone());
			tokio::spawn(async move {
				let mut done = 0u64;
				while running.load(std::sync::atomic::Ordering::SeqCst) {
					if run_multiaction_once(&device, &context, &children, &delays).await.is_err() {
						break;
					}
					done += 1;
					if cycle_number > 0 && done >= cycle_number {
						break;
					}
					tokio::time::sleep(Duration::from_millis(cycle_delay)).await;
					let still_shown = {
						let mut locks = acquire_locks_mut().await;
						locks.device_stores.get_selected_profile(&device).map(|p| p == context.profile).unwrap_or(false)
					};
					if !still_shown {
						break;
					}
				}
				LOOPS.remove(&loop_key);
			});
			return Ok(());
		}

		run_multiaction_once(device, &context, &children, &delays).await?;
	} else if crate::pages::is_cycle_parent(&instance.action.uuid) {
		let children = instance.children.as_ref().unwrap();
		if children.is_empty() {
			return Ok(());
		}
		if instance.action.uuid == crate::pages::RANDOM {
			// The child picked here is the one that gets the release too.
			instance.current_state = random_below(children.len()) as u16;
		}
		let children = instance.children.as_ref().unwrap();
		let child = &children[(instance.current_state as usize).min(children.len() - 1)];
		send_to_plugin(
			&child.action.plugin,
			&KeyEvent {
				event: "keyDown",
				action: child.action.uuid.clone(),
				context: child.context.clone(),
				device: child.context.device.clone(),
				payload: GenericInstancePayload::new(child),
			},
		)
		.await?;
	} else {
		send_to_plugin(
			&instance.action.plugin,
			&KeyEvent {
				event: "keyDown",
				action: instance.action.uuid.clone(),
				context: instance.context.clone(),
				device: instance.context.device.clone(),
				payload: GenericInstancePayload::new(instance),
			},
		)
		.await?;
	}

	Ok(())
}

pub async fn key_up(device: &str, key: u8) -> Result<(), anyhow::Error> {
	let mut locks = acquire_locks_mut().await;
	let selected_profile = locks.device_stores.get_selected_profile(device)?;
	let context = Context {
		device: device.to_owned(),
		profile: selected_profile.to_owned(),
		controller: "Keypad".to_owned(),
		position: key,
	};

	let _ = key_moved(crate::APP_HANDLE.get().unwrap(), context.clone(), false).await;
	let Some((_, expected_context)) = KEY_DOWN_TARGETS.remove(&(device.to_owned(), key)) else {
		return Ok(());
	};
	if context != expected_context {
		return Ok(());
	}

	let slot = get_slot_mut(&context, &mut locks).await?;
	let Some(instance) = slot else { return Ok(()) };

	if instance.action.uuid == crate::pages::SCENE_SHIFT {
		let (device, profile, settings) = (context.device.clone(), context.profile.clone(), instance.settings.clone());
		drop(locks);
		return crate::pages::scene_shift(&device, &profile, &settings).await;
	}
	if instance.action.uuid == crate::pages::GOTO {
		let number = instance.settings.get("PageIndex").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as u32;
		let (device, profile) = (context.device.clone(), context.profile.clone());
		drop(locks);
		return crate::pages::goto_page(&device, &profile, number).await;
	}
	if instance.action.uuid == crate::pages::INDICATOR {
		return Ok(());
	}
	if instance.action.uuid == crate::pages::OPEN_CHILD {
		let (settings, instance_context) = (instance.settings.clone(), instance.context.clone());
		drop(locks);
		return crate::pages::open_folder(&context, &instance_context, &settings).await;
	}
	if instance.action.uuid == crate::pages::BACK {
		let (device, settings) = (context.device.clone(), instance.settings.clone());
		drop(locks);
		return crate::pages::back_to_parent(&device, &settings).await;
	}
	if instance.action.uuid == "com.hotspot.streamdock.device.devsleep" {
		let device = context.device.clone();
		drop(locks);
		// The panel goes dark; the next press on the device wakes it (Stream Dock: `devsleep`).
		return crate::device_sleep::sleep_device(device).await;
	}
	if crate::pages::is_page_action(&instance.action.uuid) {
		let step = if instance.action.uuid == crate::pages::PREVIOUS { -1 } else { 1 };
		let (device, profile) = (context.device.clone(), context.profile.clone());
		drop(locks);
		return crate::pages::navigate(&device, &profile, step).await;
	}

	if crate::pages::is_cycle_parent(&instance.action.uuid) {
		let index = instance.current_state as usize;
		let children = instance.children.as_ref().unwrap();
		if children.is_empty() {
			return Ok(());
		}
		let child = &children[index.min(children.len() - 1)];
		send_to_plugin(
			&child.action.plugin,
			&KeyEvent {
				event: "keyUp",
				action: child.action.uuid.clone(),
				context: child.context.clone(),
				device: child.context.device.clone(),
				payload: GenericInstancePayload::new(child),
			},
		)
		.await?;
		// Toggle moves on to the next child; LunBo turns by itself and Random picks again at the next press.
		if instance.action.uuid == crate::pages::TOGGLE {
			instance.current_state = ((index + 1) % instance.children.as_ref().unwrap().len()) as u16;
		}
	} else if instance.action.uuid != "opendeck.multiaction" {
		if instance.states.len() == 2 && !instance.action.disable_automatic_states {
			instance.current_state = (instance.current_state + 1) % (instance.states.len() as u16);
		}
		send_to_plugin(
			&instance.action.plugin,
			&KeyEvent {
				event: "keyUp",
				action: instance.action.uuid.clone(),
				context: instance.context.clone(),
				device: instance.context.device.clone(),
				payload: GenericInstancePayload::new(instance),
			},
		)
		.await?;
	};

	let _ = update_state(crate::APP_HANDLE.get().unwrap(), instance.context.clone(), &mut locks).await;
	mark_profile_stale(device, &mut locks).await?;

	Ok(())
}
