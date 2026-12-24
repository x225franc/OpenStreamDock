//! Stream Dock "Toolbox" actions: Hotkey, Hotkey Switch, Text, Website and Open.
//! They use Stream Dock's own action ids and settings format, so profiles imported from Stream Dock work unchanged.
//! Settings layout and behaviour were read from Stream Dock's own profiles and from `SDActionCanvasLabel::performAction`.

use openaction::*;
use serde::{Deserialize, Serialize};

use crate::input_simulation::execute_input;

/// Opens the Windows file dialog (the plugin has no window of its own, so PowerShell shows it) and returns the chosen file.
fn pick_file() -> Option<String> {
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms; \
			$owner = New-Object System.Windows.Forms.Form -Property @{TopMost = $true}; \
			$dialog = New-Object System.Windows.Forms.OpenFileDialog; \
			$dialog.Title = 'Select an application or a file'; \
			$dialog.Filter = 'Applications (*.exe;*.lnk;*.bat;*.cmd;*.scr)|*.exe;*.lnk;*.bat;*.cmd;*.scr|All files (*.*)|*.*'; \
			if ($dialog.ShowDialog($owner) -eq 'OK') { [Console]::Out.Write($dialog.FileName) }";
		let output = std::process::Command::new("powershell")
			.args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", script])
			.creation_flags(0x0800_0000)
			.output()
			.ok()?;
		let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
		if path.is_empty() { None } else { Some(path) }
	}
	#[cfg(not(windows))]
	{
		None
	}
}

/// The "Browse" button of a panel: lets the user pick a file, stores it as the path and shows it in the panel.
async fn browse(instance: &Instance, payload: &serde_json::Value, store: impl FnOnce(String) -> serde_json::Value) -> OpenActionResult<()> {
	if payload.get("browse").is_none() {
		return Ok(());
	}
	if let Some(path) = tokio::task::spawn_blocking(pick_file).await.ok().flatten() {
		instance.set_settings(&store(path.clone())).await?;
		instance.send_to_property_inspector(serde_json::json!({ "path": path })).await?;
	}
	Ok(())
}

/// One shortcut as Stream Dock stores it: modifier flags plus a Windows virtual-key code (-1 = empty).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Hotkey {
	#[serde(rename = "KeyCtrl")]
	ctrl: bool,
	#[serde(rename = "RKeyCtrl")]
	rctrl: bool,
	#[serde(rename = "KeyShift")]
	shift: bool,
	#[serde(rename = "RKeyShift")]
	rshift: bool,
	#[serde(rename = "KeyOption")]
	alt: bool,
	#[serde(rename = "RKeyOption")]
	ralt: bool,
	#[serde(rename = "KeyCmd")]
	meta: bool,
	#[serde(rename = "RKeyCmd")]
	rmeta: bool,
	#[serde(rename = "VKeyCode")]
	vk: i64,
}

impl Hotkey {
	fn is_empty(&self) -> bool {
		self.vk < 0 && !(self.ctrl || self.rctrl || self.shift || self.rshift || self.alt || self.ralt || self.meta || self.rmeta)
	}

	/// The input to simulate: modifiers down, the key clicked, modifiers released in reverse order.
	fn to_ron(&self) -> Option<String> {
		if self.is_empty() {
			return None;
		}
		let modifiers: Vec<&str> = [
			(self.ctrl, "Control"),
			(self.rctrl, "RControl"),
			(self.shift, "Shift"),
			(self.rshift, "RShift"),
			(self.alt, "Alt"),
			(self.ralt, "Alt"),
			(self.meta, "Meta"),
			(self.rmeta, "Meta"),
		]
		.into_iter()
		.filter(|(on, _)| *on)
		.map(|(_, name)| name)
		.collect();
		let mut tokens: Vec<String> = modifiers.iter().map(|m| format!("Key({m}, Press)")).collect();
		if self.vk >= 0 {
			tokens.push(format!("Key(Other({}), Click)", self.vk));
		}
		tokens.extend(modifiers.iter().rev().map(|m| format!("Key({m}, Release)")));
		Some(format!("[{}]", tokens.join(", ")))
	}
}

impl Hotkey {
	/// Modifiers (as virtual key codes) and the key, for the native sender.
	fn to_keys(&self) -> (Vec<u16>, Option<u16>) {
		use crate::winkeys::*;
		// Stream Dock's own order (`getHotkeyActionValues`): Windows, Ctrl, Shift, Alt.
		let modifiers = [
			(self.meta, META),
			(self.rmeta, RMETA),
			(self.ctrl, CONTROL),
			(self.rctrl, RCONTROL),
			(self.shift, SHIFT),
			(self.rshift, RSHIFT),
			(self.alt, ALT),
			(self.ralt, RALT),
		]
		.into_iter()
		.filter(|(on, _)| *on)
		.map(|(_, vk)| vk)
		.collect();
		(modifiers, u16::try_from(self.vk).ok().filter(|vk| *vk > 0))
	}
}

/// `scan_codes`: Super Hotkeys send the hardware scan codes, which games reading the keyboard directly also receive.
async fn send_as(hotkey: Option<&Hotkey>, scan_codes: bool) {
	let Some(hotkey) = hotkey.filter(|hotkey| !hotkey.is_empty()) else { return };
	if cfg!(windows) {
		let (modifiers, key) = hotkey.to_keys();
		crate::winkeys::send(modifiers, key, scan_codes).await;
	} else if let Some(ron) = hotkey.to_ron()
		&& let Err(error) = execute_input(Some(ron)).await
	{
		log::warn!("Failed to send hotkey: {error}");
	}
}

async fn send(hotkey: Option<&Hotkey>) {
	send_as(hotkey, false).await;
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct HotkeySettings {
	#[serde(rename = "Coalesce")]
	coalesce: bool,
	#[serde(rename = "Hotkeys")]
	hotkeys: Vec<Hotkey>,
	/// 0: Click (the shortcut is sent once when the key is pressed), 1: LongPress (the shortcut is held down while the key is held,
	/// repeating like a keyboard key), anything else: held down without repeating.
	#[serde(rename = "hotkeyRadioButtonIndex")]
	mode: i64,
	/// Hotkey Switch: which of the two shortcuts goes out next.
	#[serde(rename = "Index")]
	index: usize,
	/// Click mode: how many times the shortcut is sent (`executionTimes`, 1 by default).
	#[serde(rename = "executionTimes")]
	times: Option<u32>,
}

/// A shortcut held down by a LongPress key: the task that repeats it, and the keys to release.
struct Held {
	repeat: Option<tokio::task::JoinHandle<()>>,
	keys: Vec<u16>,
	scan_codes: bool,
}
static HELD: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, Held>>> = std::sync::LazyLock::new(Default::default);
/// A key repeats after 400 ms, then every 40 ms (the timers of `performActionKeyDown`).
const REPEAT_DELAY: std::time::Duration = std::time::Duration::from_millis(400);
const REPEAT_RATE: std::time::Duration = std::time::Duration::from_millis(40);

/// Win+L locks the computer: Stream Dock sends it when the key is released, never twice.
fn is_win_l(hotkey: &Hotkey) -> bool {
	let (modifiers, key) = hotkey.to_keys();
	key == Some(0x4C) && modifiers.iter().all(|m| matches!(*m, crate::winkeys::META | crate::winkeys::RMETA)) && !modifiers.is_empty()
}

/// A key press uses the first shortcut only (the knobs use all three: left, right, press).
async fn hotkey_down(instance: &Instance, settings: &HotkeySettings, scan_codes: bool) {
	let Some(hotkey) = settings.hotkeys.first().filter(|hotkey| !hotkey.is_empty()) else { return };
	if settings.mode <= 0 {
		if !is_win_l(hotkey) {
			for _ in 0..settings.times.unwrap_or(1).clamp(1, 99) {
				send_as(Some(hotkey), scan_codes).await;
			}
		}
		return;
	}
	// LongPress: modifiers down, then the key; released with the key. Mode 1 also repeats the last key like a held keyboard key.
	let (modifiers, key) = hotkey.to_keys();
	let mut keys = modifiers;
	keys.extend(key);
	let Some(&last) = keys.last() else { return };
	crate::winkeys::press_keys(keys.clone(), false, scan_codes).await;
	let repeat = (settings.mode == 1).then(|| {
		tokio::spawn(async move {
			tokio::time::sleep(REPEAT_DELAY).await;
			loop {
				crate::winkeys::press_keys(vec![last], false, scan_codes).await;
				tokio::time::sleep(REPEAT_RATE).await;
			}
		})
	});
	if let Some(previous) = HELD.lock().unwrap().insert(format!("{:?}", instance.instance_id), Held { repeat, keys, scan_codes })
		&& let Some(task) = previous.repeat
	{
		task.abort();
	}
}

async fn hotkey_up(instance: &Instance, settings: &HotkeySettings, scan_codes: bool) {
	let held = HELD.lock().unwrap().remove(&format!("{:?}", instance.instance_id));
	if let Some(held) = held {
		if let Some(task) = held.repeat {
			task.abort();
		}
		let mut keys = held.keys;
		keys.reverse();
		crate::winkeys::press_keys(keys, true, held.scan_codes).await;
		return;
	}
	if let Some(hotkey) = settings.hotkeys.first().filter(|hotkey| settings.mode <= 0 && is_win_l(hotkey)) {
		send_as(Some(hotkey), scan_codes).await;
	}
}

async fn hotkey_rotate(settings: &HotkeySettings, ticks: i16, scan_codes: bool) {
	let hotkey = settings.hotkeys.get(if ticks < 0 { 0 } else { 1 });
	for _ in 0..ticks.unsigned_abs() {
		send_as(hotkey, scan_codes).await;
	}
}

/// Key: send the first shortcut. Knob: shortcut 0 turning left, 1 turning right, 2 on press (as in Stream Dock).
/// Keys go by virtual key, as a normal keyboard press for the application in front.
pub struct HotkeyAction;
#[async_trait]
impl Action for HotkeyAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.hotkey";
	type Settings = HotkeySettings;

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		hotkey_down(instance, settings, false).await;
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		hotkey_up(instance, settings, false).await;
		Ok(())
	}

	async fn dial_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		send(settings.hotkeys.get(2)).await;
		Ok(())
	}

	async fn dial_rotate(&self, _instance: &Instance, settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		hotkey_rotate(settings, ticks, false).await;
		Ok(())
	}
}

/// Super Hotkeys: same settings as Hotkey, but the keys go by hardware scan code ("Avoid game key blocking" in Stream Dock), so games
/// that read the keyboard directly receive them too.
pub struct SuperHotkeyAction;
#[async_trait]
impl Action for SuperHotkeyAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.super.hotkey";
	type Settings = HotkeySettings;

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		hotkey_down(instance, settings, true).await;
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		hotkey_up(instance, settings, true).await;
		Ok(())
	}

	async fn dial_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		send_as(settings.hotkeys.get(2), true).await;
		Ok(())
	}

	async fn dial_rotate(&self, _instance: &Instance, settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		hotkey_rotate(settings, ticks, true).await;
		Ok(())
	}
}

/// Alternates between the first and the second shortcut on every press, each key on its own (Stream Dock keeps an `Index` per key;
/// the key's two images follow, the host changes them on every press).
pub struct HotkeySwitchAction;
static SWITCH_INDEX: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, usize>>> = std::sync::LazyLock::new(Default::default);
#[async_trait]
impl Action for HotkeySwitchAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.hotkeySwitch";
	type Settings = HotkeySettings;

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		let index = {
			let mut indexes = SWITCH_INDEX.lock().unwrap();
			let index = indexes.entry(format!("{:?}", instance.instance_id)).or_insert(settings.index.min(1));
			let current = *index;
			*index = usize::from(current == 0);
			current
		};
		send(settings.hotkeys.get(index)).await;
		Ok(())
	}
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct TextSettings {
	#[serde(rename = "pastedText")]
	text: String,
	#[serde(rename = "isSendingEnter")]
	enter: bool,
	/// "Use copy-and-paste input": the text goes through the clipboard and Ctrl+V (faster, and handles any characters).
	#[serde(rename = "useCopyAndPaste")]
	copy_paste: bool,
}

/// Types the text, then presses Enter if asked.
pub struct TextAction;
#[async_trait]
impl Action for TextAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.text";
	type Settings = TextSettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		#[cfg(windows)]
		if settings.copy_paste && !settings.text.is_empty() {
			// Stream Dock's `onCopyPasteTextData`: copy the text, paste it, press Enter if asked. The previous clipboard text comes back.
			let (text, enter) = (settings.text.clone(), settings.enter);
			tokio::task::spawn_blocking(move || {
				let previous = crate::winkeys::clipboard_text();
				if crate::winkeys::set_clipboard_text(&text) {
					crate::winkeys::send_combo(&[crate::winkeys::CONTROL], Some(0x56), false);
					if enter {
						crate::winkeys::send_combo(&[], Some(0x0D), false);
					}
					std::thread::sleep(std::time::Duration::from_millis(400));
					if let Some(previous) = previous {
						crate::winkeys::set_clipboard_text(&previous);
					}
				}
			})
			.await
			.ok();
			return Ok(());
		}
		let mut tokens = Vec::new();
		if !settings.text.is_empty() {
			tokens.push(format!("Text({})", ron::to_string(&settings.text).unwrap_or_default()));
		}
		if settings.enter {
			tokens.push("Key(Return, Click)".to_owned());
		}
		if !tokens.is_empty()
			&& let Err(error) = execute_input(Some(format!("[{}]", tokens.join(", ")))).await
		{
			log::warn!("Failed to type text: {error}");
		}
		Ok(())
	}
}

/// Password: types the saved text exactly like Text does (Stream Dock handles both with the same code).
pub struct PasswordAction;
#[async_trait]
impl Action for PasswordAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.password";
	type Settings = TextSettings;

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		TextAction.key_down(instance, settings).await
	}
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct PathSettings {
	path: String,
	#[serde(rename = "appArguments")]
	arguments: String,
	/// "Open/Display": run the application with its window shown (the default) or minimised.
	#[serde(rename = "openShowState")]
	show: Option<bool>,
}

/// Opens a web address in the default browser (a missing scheme is completed with https://).
pub struct WebsiteAction;
#[async_trait]
impl Action for WebsiteAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.website";
	type Settings = PathSettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		let url = settings.path.trim();
		if url.is_empty() {
			return Ok(());
		}
		let url = if url.contains("://") || url.starts_with("mailto:") { url.to_owned() } else { format!("https://{url}") };
		open_url(url).await?;
		Ok(())
	}
}

fn start(path: &str, arguments: &str, show: bool) {
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		// A screen saver run without arguments opens its settings ("This screen saver has no options"): /s makes it run.
		if arguments.trim().is_empty() && path.to_ascii_lowercase().ends_with(".scr") {
			if let Err(error) = std::process::Command::new(path).arg("/s").creation_flags(0x0800_0000).spawn() {
				log::warn!("Failed to start the screen saver {path}: {error}");
			}
			return;
		}
		let mut command = std::process::Command::new("cmd");
		command.args(["/C", "start", ""]);
		if !show {
			command.arg("/min");
		}
		command.arg(path);
		if !arguments.trim().is_empty() {
			command.raw_arg(arguments);
		}
		if let Err(error) = command.creation_flags(0x0800_0000).spawn() {
			log::warn!("Failed to open {path}: {error}");
		}
	}
	#[cfg(not(windows))]
	{
		let mut command = std::process::Command::new("xdg-open");
		command.arg(path);
		if let Err(error) = command.spawn() {
			log::warn!("Failed to open {path}: {error} ({arguments})");
		}
	}
}

/// Opens a file, folder or application, with optional arguments.
pub struct OpenAction;
#[async_trait]
impl Action for OpenAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.open";
	type Settings = PathSettings;

	async fn send_to_plugin(&self, instance: &Instance, settings: &Self::Settings, payload: &serde_json::Value) -> OpenActionResult<()> {
		browse(instance, payload, |path| {
			let mut updated = settings.clone();
			updated.path = path;
			serde_json::to_value(updated).unwrap_or_default()
		})
		.await
	}

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		if !settings.path.trim().is_empty() {
			start(settings.path.trim(), &settings.arguments, settings.show.unwrap_or(true));
		}
		Ok(())
	}
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct OpenAppsSettings {
	#[serde(rename = "appId")]
	app_id: i64,
	applications: Vec<PathSettings>,
}

/// Opens the application chosen in the list of applications saved with the action.
pub struct OpenAppsAction;
#[async_trait]
impl Action for OpenAppsAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.openApps";
	type Settings = OpenAppsSettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		if let Ok(index) = usize::try_from(settings.app_id)
			&& let Some(app) = settings.applications.get(index)
			&& !app.path.trim().is_empty()
		{
			start(app.path.trim(), "", true);
		}
		Ok(())
	}
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct CloseSettings {
	path: String,
	#[serde(rename = "forceOut")]
	force: bool,
}

/// Closes every running instance of the application at `path` (forcefully when asked).
pub struct CloseAction;
#[async_trait]
impl Action for CloseAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.close";
	type Settings = CloseSettings;

	async fn send_to_plugin(&self, instance: &Instance, settings: &Self::Settings, payload: &serde_json::Value) -> OpenActionResult<()> {
		browse(instance, payload, |path| {
			let mut updated = settings.clone();
			updated.path = path;
			serde_json::to_value(updated).unwrap_or_default()
		})
		.await
	}

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		let name = std::path::Path::new(settings.path.trim()).file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
		if name.is_empty() {
			return Ok(());
		}
		#[cfg(windows)]
		{
			use std::os::windows::process::CommandExt;
			let mut command = std::process::Command::new("taskkill");
			command.args(["/IM", &name]);
			if settings.force {
				command.arg("/F");
			}
			if let Err(error) = command.creation_flags(0x0800_0000).spawn() {
				log::warn!("Failed to close {name}: {error}");
			}
		}
		#[cfg(not(windows))]
		if let Err(error) = std::process::Command::new("pkill").arg("-x").arg(&name).spawn() {
			log::warn!("Failed to close {name}: {error}");
		}
		Ok(())
	}
}

fn number(value: &serde_json::Value, key: &str, default: i64) -> i64 {
	value.get(key).and_then(serde_json::Value::as_i64).unwrap_or(default)
}

fn flag(value: &serde_json::Value, key: &str) -> bool {
	value.get(key).and_then(serde_json::Value::as_bool).unwrap_or(false)
}

/// Mouse event. Settings (read from Stream Dock's `performAction`): `mouseEventIndex` 0 click, 1 double click, 2 move, 3 wheel,
/// 4 drag and drop; `mouseButtonIndex` 0 left / 1 right (0 vertical / 1 horizontal for the wheel); `xCoordinate`/`yCoordinate`
/// (-1 = where the pointer is), `xCoordinateDest`/`yCoordinateDest` for the drag, `amountOfWheelMovement`, and the modifiers
/// `Win`, `Shift`, `Ctrl`, `Alt` held down when `openModifier` is not 0. The knob keeps its own copies with a `Knob` suffix.
pub struct MouseEventAction;
impl MouseEventAction {
	async fn run(settings: &serde_json::Value, knob: bool, scroll_ticks: Option<i16>) {
		let suffix = if knob { "Knob" } else { "" };
		let event = if scroll_ticks.is_some() { 3 } else { number(settings, &format!("mouseEventIndex{suffix}"), 0) };
		let button = number(settings, &format!("mouseButtonIndex{suffix}"), 0);
		let (x, y) = (number(settings, &format!("xCoordinate{suffix}"), -1), number(settings, &format!("yCoordinate{suffix}"), -1));
		let (dx, dy) = (number(settings, "xCoordinateDest", -1), number(settings, "yCoordinateDest", -1));
		let amount = number(settings, if knob { "amountOfWheelMovementknob" } else { "amountOfWheelMovement" }, 1).max(1);
		let named = if button == 1 { "Right" } else { "Left" };

		let mut modifiers = Vec::new();
		if number(settings, "openModifier", 0) != 0 {
			for (key, name) in [("Win", "Meta"), ("Shift", "Shift"), ("Ctrl", "Control"), ("Alt", "Alt")] {
				if flag(settings, key) {
					modifiers.push(name);
				}
			}
		}
		let mut tokens: Vec<String> = modifiers.iter().map(|m| format!("Key({m}, Press)")).collect();
		let go_to = |tokens: &mut Vec<String>, x: i64, y: i64| {
			if x >= 0 && y >= 0 {
				tokens.push(format!("MoveMouse({x}, {y}, Abs)"));
			}
		};
		match event {
			0 => {
				go_to(&mut tokens, x, y);
				tokens.push(format!("Button({named}, Click)"));
			}
			1 => {
				go_to(&mut tokens, x, y);
				tokens.push(format!("Button({named}, Click)"));
				tokens.push(format!("Button({named}, Click)"));
			}
			2 => go_to(&mut tokens, x, y),
			3 => {
				let direction = scroll_ticks.map_or(1, |t| if t < 0 { -1 } else { 1 });
				let axis = if button == 1 { "Horizontal" } else { "Vertical" };
				tokens.push(format!("Scroll({}, {axis})", amount * direction * i64::from(scroll_ticks.map_or(1, |t| t.unsigned_abs().max(1)))));
			}
			4 => {
				go_to(&mut tokens, x, y);
				tokens.push("Button(Left, Press)".to_owned());
				go_to(&mut tokens, dx, dy);
				tokens.push("Button(Left, Release)".to_owned());
			}
			_ => {}
		}
		tokens.extend(modifiers.iter().rev().map(|m| format!("Key({m}, Release)")));
		if let Err(error) = execute_input(Some(format!("[{}]", tokens.join(", ")))).await {
			log::warn!("Failed to send mouse event: {error}");
		}
	}
}
/// Modifiers a knob keeps held while it turns, and which turn it was held for: Stream Dock holds them until 500 ms after the last
/// tick (a timer restarted by each tick), so Ctrl + wheel zooms smoothly instead of tapping Ctrl for every tick.
static KNOB_HELD: std::sync::LazyLock<std::sync::Mutex<(Vec<&'static str>, u64)>> = std::sync::LazyLock::new(Default::default);

async fn knob_keys(names: &[&'static str], press: bool) {
	if names.is_empty() {
		return;
	}
	let action = if press { "Press" } else { "Release" };
	let tokens = names.iter().map(|m| format!("Key({m}, {action})")).collect::<Vec<_>>().join(", ");
	if let Err(error) = execute_input(Some(format!("[{tokens}]"))).await {
		log::warn!("Failed to {} the held modifiers: {error}", action.to_lowercase());
	}
}

/// Presses the modifiers that are not down yet and restarts the 500 ms wait before they are let go.
async fn hold_knob_modifiers(modifiers: Vec<&'static str>) {
	if modifiers.is_empty() {
		return;
	}
	let (to_press, generation) = {
		let mut held = KNOB_HELD.lock().unwrap();
		held.1 += 1;
		let to_press: Vec<&'static str> = modifiers.iter().copied().filter(|m| !held.0.contains(m)).collect();
		held.0.extend(to_press.iter().copied());
		(to_press, held.1)
	};
	knob_keys(&to_press, true).await;
	tokio::spawn(async move {
		tokio::time::sleep(std::time::Duration::from_millis(500)).await;
		let release = {
			let mut held = KNOB_HELD.lock().unwrap();
			if held.1 != generation {
				return;
			}
			std::mem::take(&mut held.0)
		};
		knob_keys(&release, false).await;
	});
}

impl MouseEventAction {
	fn held_modifiers(settings: &serde_json::Value) -> Vec<&'static str> {
		if number(settings, "openModifier", 0) == 0 {
			return Vec::new();
		}
		[("Win", "Meta"), ("Shift", "Shift"), ("Ctrl", "Control"), ("Alt", "Alt")].into_iter().filter(|(key, _)| flag(settings, key)).map(|(_, name)| name).collect()
	}

	/// A knob turn (`performActionKnob`): `mouseEventIndexKnob` 0 scrolls (`mouseButtonIndexKnob` 0 vertical / 1 horizontal, by
	/// `amountOfWheelMovementknob`), 1 moves the pointer by `xCoordinateKnob` / `yCoordinateKnob` per tick.
	async fn knob_rotate(settings: &serde_json::Value, ticks: i16) {
		let direction = if ticks < 0 { -1 } else { 1 };
		let count = i64::from(ticks.unsigned_abs().max(1));
		hold_knob_modifiers(Self::held_modifiers(settings)).await;
		let token = if number(settings, "mouseEventIndexKnob", 0) == 1 {
			let (dx, dy) = (number(settings, "xCoordinateKnob", 0), number(settings, "yCoordinateKnob", 0));
			format!("MoveMouse({}, {}, Rel)", dx * direction * count, dy * direction * count)
		} else {
			let axis = if number(settings, "mouseButtonIndexKnob", 0) == 1 { "Horizontal" } else { "Vertical" };
			let amount = number(settings, "amountOfWheelMovementknob", 1).max(1);
			format!("Scroll({}, {axis})", amount * direction * count)
		};
		if let Err(error) = execute_input(Some(format!("[{token}]"))).await {
			log::warn!("Failed to send the knob mouse event: {error}");
		}
	}

	/// A knob press: a click (`mouseEventIndexKnob` 0) or double click (1) of the button `mouseButtonIndexKnob` (0 left, 1 right, 2 middle,
	/// 3 horizontal wheel, 4 and 5 the side buttons).
	async fn knob_press(settings: &serde_json::Value) {
		let (x, y) = (number(settings, "xCoordinateKnob", -1), number(settings, "yCoordinateKnob", -1));
		let repeat = if number(settings, "mouseEventIndexKnob", 0) == 0 { 1 } else { 2 };
		let mut tokens = Vec::new();
		if x > 0 || y > 0 {
			tokens.push(format!("MoveMouse({x}, {y}, Abs)"));
		}
		let button = match number(settings, "mouseButtonIndexKnob", 0) {
			1 => "Right",
			2 => "Middle",
			3 => "",
			4 => "Back",
			5 => "Forward",
			_ => "Left",
		};
		for _ in 0..repeat {
			tokens.push(if button.is_empty() { "Scroll(1, Horizontal)".to_owned() } else { format!("Button({button}, Click)") });
		}
		if let Err(error) = execute_input(Some(format!("[{}]", tokens.join(", ")))).await {
			log::warn!("Failed to send the knob mouse click: {error}");
		}
	}
}

#[async_trait]
impl Action for MouseEventAction {
	const UUID: &'static str = "com.hotspot.streamdock.mouse.event";
	type Settings = serde_json::Value;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		Self::run(settings, false, None).await;
		Ok(())
	}

	async fn dial_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		Self::knob_press(settings).await;
		Ok(())
	}

	async fn dial_rotate(&self, _instance: &Instance, settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		Self::knob_rotate(settings, ticks).await;
		Ok(())
	}
}
