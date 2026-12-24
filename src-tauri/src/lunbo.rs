//! Stream Dock's "LunBo" Multi Action: a key that turns through its children's images by itself (a `QTimer` whose interval is the
//! `StepTime` setting, 1500 ms by default). A press runs the child that is showing; this module only moves the picture along.

use crate::events::frontend::instances::update_state;
use crate::shared::{ActionContext, DEVICES};
use crate::store::profiles::acquire_locks_mut;

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How often the keys are looked at; the step itself is the key's own `StepTime`.
const LOOK: Duration = Duration::from_millis(250);
const DEFAULT_STEP: u64 = 1500;

/// Runs for the life of the application.
pub async fn run() {
	// When each carousel key moves next, by device / profile / position.
	let mut due: HashMap<String, Instant> = HashMap::new();
	loop {
		tokio::time::sleep(LOOK).await;
		if DEVICES.is_empty() {
			due.clear();
			continue;
		}
		let now = Instant::now();
		let mut locks = acquire_locks_mut().await;
		let mut moved: Vec<ActionContext> = vec![];
		let mut seen: Vec<String> = vec![];
		for device in DEVICES.iter().map(|d| d.key().clone()).collect::<Vec<_>>() {
			let Ok(profile) = locks.device_stores.get_selected_profile(&device) else { continue };
			let Some(info) = DEVICES.get(&device).map(|d| d.clone()) else { continue };
			let Ok(store) = locks.profile_stores.get_profile_store_mut(&info, &profile).await else { continue };
			for instance in store.value.keys.iter_mut().flatten() {
				if instance.action.uuid != crate::pages::LUNBO {
					continue;
				}
				let count = instance.children.as_ref().map(|c| c.len()).unwrap_or(0);
				if count < 2 {
					continue;
				}
				let id = format!("{device}/{profile}/{}", instance.context.position);
				seen.push(id.clone());
				let step = instance.settings.get("StepTime").and_then(|v| v.as_u64()).unwrap_or(DEFAULT_STEP).max(200);
				let at = due.entry(id).or_insert(now + Duration::from_millis(step));
				if *at > now {
					continue;
				}
				*at = now + Duration::from_millis(step);
				instance.current_state = ((instance.current_state as usize + 1) % count) as u16;
				moved.push(instance.context.clone());
			}
		}
		due.retain(|id, _| seen.contains(id));
		if let Some(app) = crate::APP_HANDLE.get() {
			for context in moved {
				let _ = update_state(app, context, &mut locks).await;
			}
		}
	}
}
