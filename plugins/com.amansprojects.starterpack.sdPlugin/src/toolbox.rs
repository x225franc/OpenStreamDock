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

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct PathSettings {
	path: String,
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

/// Opens a file, folder or application with its default handler.
pub struct OpenAction;
#[async_trait]
impl Action for OpenAction {
	const UUID: &'static str = "com.hotspot.streamdock.system.open";
	type Settings = PathSettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		let path = settings.path.trim();
		if path.is_empty() {
			return Ok(());
		}
		#[cfg(windows)]
		{
			use std::os::windows::process::CommandExt;
			let result = std::process::Command::new("cmd").args(["/C", "start", "", path]).creation_flags(0x0800_0000).spawn();
			if let Err(error) = result {
				log::warn!("Failed to open {path}: {error}");
			}
		}
		#[cfg(not(windows))]
		if let Err(error) = std::process::Command::new("xdg-open").arg(path).spawn() {
			log::warn!("Failed to open {path}: {error}");
		}
		Ok(())
	}
}
