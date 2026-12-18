//! Stream Dock "Toolbox" actions: Hotkey, Hotkey Switch, Text, Website and Open.
//! They use Stream Dock's own action ids and settings format, so profiles imported from Stream Dock work unchanged.
//! Settings layout and behaviour were read from Stream Dock's own profiles and from `SDActionCanvasLabel::performAction`.

use std::sync::atomic::{AtomicBool, Ordering};

use openaction::*;
use serde::{Deserialize, Serialize};

use crate::input_simulation::execute_input;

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

async fn send(hotkey: Option<&Hotkey>) {
	if let Some(ron) = hotkey.and_then(Hotkey::to_ron)
		&& let Err(error) = execute_input(Some(ron)).await
	{
		log::warn!("Failed to send hotkey: {error}");
	}
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct HotkeySettings {
	#[serde(rename = "Coalesce")]
	coalesce: bool,
	#[serde(rename = "Hotkeys")]
	hotkeys: Vec<Hotkey>,
}

/// Key: send the first shortcut. Knob: shortcut 0 turning left, 1 turning right, 2 on press (as in Stream Dock).
pub struct HotkeyAction;
#[async_trait]
impl Action for HotkeyAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.hotkey";
	type Settings = HotkeySettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		send(settings.hotkeys.first()).await;
		Ok(())
	}

	async fn dial_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		send(settings.hotkeys.get(2)).await;
		Ok(())
	}

	async fn dial_rotate(&self, _instance: &Instance, settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		let hotkey = settings.hotkeys.get(if ticks < 0 { 0 } else { 1 });
		for _ in 0..ticks.unsigned_abs() {
			send(hotkey).await;
		}
		Ok(())
	}
}

/// Super Hotkey: same settings and behaviour as Hotkey.
pub struct SuperHotkeyAction;
#[async_trait]
impl Action for SuperHotkeyAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.super.hotkey";
	type Settings = HotkeySettings;

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		HotkeyAction.key_down(instance, settings).await
	}
}

/// Alternates between the first and the second shortcut on every press.
pub struct HotkeySwitchAction;
static SWITCH_SECOND: AtomicBool = AtomicBool::new(false);
#[async_trait]
impl Action for HotkeySwitchAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.hotkeySwitch";
	type Settings = HotkeySettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		let second = SWITCH_SECOND.fetch_xor(true, Ordering::Relaxed);
		send(settings.hotkeys.get(usize::from(second))).await;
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
}

/// Types the text, then presses Enter if asked.
pub struct TextAction;
#[async_trait]
impl Action for TextAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.text";
	type Settings = TextSettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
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

fn start(path: &str, arguments: &str) {
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		let mut command = std::process::Command::new("cmd");
		command.args(["/C", "start", "", path]);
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

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		if !settings.path.trim().is_empty() {
			start(settings.path.trim(), &settings.arguments);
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
			start(app.path.trim(), "");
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
#[async_trait]
impl Action for MouseEventAction {
	const UUID: &'static str = "com.hotspot.streamdock.mouse.event";
	type Settings = serde_json::Value;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		Self::run(settings, false, None).await;
		Ok(())
	}

	async fn dial_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		Self::run(settings, true, None).await;
		Ok(())
	}

	async fn dial_rotate(&self, _instance: &Instance, settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		Self::run(settings, true, Some(ticks)).await;
		Ok(())
	}
}
