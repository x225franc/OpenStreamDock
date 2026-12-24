//! Stream Dock "Quick Control" / "Quick Tool" actions. The commands come from `SimulatedKeyboardEvent` in Stream Dock's SDLibrary1.dll
//! (calculator, mail, music, Edge and control panel are launched with `cmd /c start ...`, sleep with `SetSuspendState`); the shortcut-based
//! ones are the standard Windows shortcuts Stream Dock sends. None of them has settings.

use openaction::*;

use crate::input_simulation::execute_input;
use crate::winkeys as W;

enum Quick {
	/// Runs `cmd /c <command>` without a console window.
	Cmd(&'static str),
	/// Sends a shortcut, written as enigo tokens.
	#[allow(dead_code)]
	Keys(&'static str),
	/// Sends a shortcut natively (modifiers and key as virtual key codes): the Windows shell ignores the generic simulator.
	Combo(&'static [u16], u16),
	/// Opens the default browser on its own start page (Stream Dock always started Edge).
	Browser,
	/// Toggles the default microphone's mute state.
	Microphone,
}

async fn run(kind: Quick) -> OpenActionResult<()> {
	match kind {
		Quick::Cmd(command) => {
			#[cfg(windows)]
			{
				use std::os::windows::process::CommandExt;
				if let Err(error) = std::process::Command::new("cmd").args(["/c", command]).creation_flags(0x0800_0000).spawn() {
					log::warn!("Failed to run `{command}`: {error}");
				}
			}
			#[cfg(not(windows))]
			log::warn!("`{command}` is only available on Windows");
		}
		Quick::Keys(tokens) => {
			if let Err(error) = execute_input(Some(tokens.to_owned())).await {
				log::warn!("Failed to send the shortcut: {error}");
			}
		}
		Quick::Combo(modifiers, key) => crate::winkeys::send(modifiers.to_vec(), Some(key), false).await,
		Quick::Browser => open_default_browser(),
		Quick::Microphone => {
			if let Err(error) = tokio::task::spawn_blocking(toggle_microphone_mute).await {
				log::warn!("Microphone toggle task failed: {error}");
			}
		}
	}
	Ok(())
}

/// The program registered for https links, started without arguments: it opens on its start page.
#[cfg(windows)]
fn open_default_browser() {
	use std::os::windows::process::CommandExt;
	fn query(key: &str, value: Option<&str>) -> Option<String> {
		let mut command = std::process::Command::new("reg");
		command.arg("query").arg(key);
		match value {
			Some(name) => command.args(["/v", name]),
			None => command.arg("/ve"),
		};
		let output = command.creation_flags(0x0800_0000).output().ok()?;
		let text = String::from_utf8_lossy(&output.stdout).into_owned();
		let line = text.lines().find(|line| line.contains("REG_SZ"))?;
		Some(line.split_once("REG_SZ")?.1.trim().to_owned())
	}
	let program = query(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice", Some("ProgId"))
		.and_then(|prog_id| query(&format!(r"HKCR\{prog_id}\shell\open\command"), None))
		.and_then(|command| {
			let command = command.trim();
			if let Some(rest) = command.strip_prefix('"') { rest.split('"').next().map(str::to_owned) } else { command.split(' ').next().map(str::to_owned) }
		})
		.filter(|path| std::path::Path::new(path).exists());
	let result = match program {
		Some(path) => std::process::Command::new(path).creation_flags(0x0800_0000).spawn().map(|_| ()),
		None => std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", "https://www.google.com"]).creation_flags(0x0800_0000).spawn().map(|_| ()),
	};
	if let Err(error) = result {
		log::warn!("Failed to open the default browser: {error}");
	}
}

#[cfg(not(windows))]
fn open_default_browser() {
	log::warn!("Opening the default browser is only available on Windows");
}

/// Mutes or unmutes the default capture device (`VolumeController::toggleMicrophoneMute` in Stream Dock).
#[cfg(windows)]
fn toggle_microphone_mute() {
	use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
	use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
	use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};

	unsafe {
		let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
		let result = (|| -> windows::core::Result<bool> {
			let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
			let device = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole)?;
			let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
			let muted = volume.GetMute()?.as_bool();
			volume.SetMute(!muted, std::ptr::null())?;
			Ok(!muted)
		})();
		match result {
			Ok(muted) => log::info!("Microphone {}", if muted { "muted" } else { "unmuted" }),
			Err(error) => log::warn!("Failed to toggle the microphone: {error}"),
		}
		if initialised {
			CoUninitialize();
		}
	}
}

/// Moves the default capture device's volume by `percent` points (`increaseMicrophoneVolume(2)` / `decreaseMicrophoneVolume(2)` in
/// Stream Dock, one call per knob tick).
#[cfg(windows)]
fn change_microphone_volume(percent: i32) {
	use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
	use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
	use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};

	unsafe {
		let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
		let result = (|| -> windows::core::Result<f32> {
			let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
			let device = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole)?;
			let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
			let level = (volume.GetMasterVolumeLevelScalar()? + percent as f32 / 100.0).clamp(0.0, 1.0);
			volume.SetMasterVolumeLevelScalar(level, std::ptr::null())?;
			Ok(level)
		})();
		if let Err(error) = result {
			log::warn!("Failed to change the microphone volume: {error}");
		}
		if initialised {
			CoUninitialize();
		}
	}
}

#[cfg(not(windows))]
fn change_microphone_volume(_percent: i32) {
	log::warn!("The microphone volume is only available on Windows");
}

#[cfg(not(windows))]
fn toggle_microphone_mute() {
	log::warn!("Microphone mute is only available on Windows");
}

macro_rules! quick_action {
	($name:ident, $uuid:literal, $kind:expr) => {
		pub struct $name;
		#[async_trait]
		impl Action for $name {
			const UUID: &'static str = $uuid;
			type Settings = serde_json::Value;

			async fn key_down(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
				run($kind).await
			}

			async fn dial_down(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
				run($kind).await
			}
		}
	};
}

// Quick Tool
quick_action!(CalculatorAction, "com.hotspot.streamdock.quicktool.calculator", Quick::Cmd("start Calc.exe"));
quick_action!(MailAction, "com.hotspot.streamdock.quicktool.mail", Quick::Cmd("explorer.exe shell:appsFolder\\microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.mail"));
quick_action!(MusicAction, "com.hotspot.streamdock.quicktool.music", Quick::Cmd("explorer.exe shell:appsFolder\\Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"));
quick_action!(HomePageAction, "com.hotspot.streamdock.quicktool.homepage", Quick::Browser);
quick_action!(ControlPanelAction, "com.hotspot.streamdock.quicktool.controlpanel", Quick::Cmd("control.exe"));
quick_action!(EmoticonsAction, "com.hotspot.streamdock.hotkey.quicktool.emoticons", Quick::Combo(&[W::META], 190));
quick_action!(NotificationAction, "com.hotspot.streamdock.hotkey.quicktool.notification", Quick::Combo(&[W::META], 78));
quick_action!(TaskManagerAction, "com.hotspot.streamdock.hotkey.quicktool.taskmanager", Quick::Combo(&[W::CONTROL, W::SHIFT], 27));
quick_action!(SearchBarAction, "com.hotspot.streamdock.hotkey.quicktool.searchbar", Quick::Combo(&[W::META], 83));

// Quick Control
quick_action!(SleepAction, "com.hotspot.streamdock.quickcontrol.sleep", Quick::Cmd("rundll32.exe powrprof.dll,SetSuspendState 0,1,0"));

/// Press: mute or unmute. On a knob, turning also moves the volume by 2 points per tick, as in Stream Dock.
pub struct MicrophoneAction;
#[async_trait]
impl Action for MicrophoneAction {
	const UUID: &'static str = "com.hotspot.streamdock.quickcontrol.microphone";
	type Settings = serde_json::Value;

	async fn key_down(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		run(Quick::Microphone).await
	}

	async fn dial_down(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		run(Quick::Microphone).await
	}

	async fn dial_rotate(&self, _instance: &Instance, _settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		let percent = i32::from(ticks).clamp(-20, 20) * 2;
		if let Err(error) = tokio::task::spawn_blocking(move || change_microphone_volume(percent)).await {
			log::warn!("Microphone volume task failed: {error}");
		}
		Ok(())
	}
}

// Windows ignores a synthetic Win+P, so the projection panel is opened by the program behind that shortcut.
quick_action!(SwitchScreenAction, "com.hotspot.streamdock.hotkey.quickcontrol.switchscreen", Quick::Cmd("DisplaySwitch.exe"));
quick_action!(SpeechRecognitionAction, "com.hotspot.streamdock.hotkey.quickcontrol.speechrecognition", Quick::Combo(&[W::META], 72));
quick_action!(DisplayDesktopAction, "com.hotspot.streamdock.hotkey.quickcontrol.displaydesktop", Quick::Combo(&[W::META], 68));
quick_action!(MuteAction, "com.hotspot.streamdock.hotkey.quickcontrol.mute", Quick::Combo(&[], 173));
quick_action!(VolumeDownAction, "com.hotspot.streamdock.hotkey.quickcontrol.volumedown", Quick::Combo(&[], 174));
quick_action!(VolumeUpAction, "com.hotspot.streamdock.hotkey.quickcontrol.volumeup", Quick::Combo(&[], 175));

// Browser (Stream Dock "Browser" plugin: plain shortcuts without settings)
quick_action!(BrowserBackAction, "com.hotspot.streamdock.hotkey.browser.back", Quick::Combo(&[W::ALT], 37));
quick_action!(BrowserForwardAction, "com.hotspot.streamdock.hotkey.browser.forward", Quick::Combo(&[W::ALT], 39));
quick_action!(BrowserRefreshAction, "com.hotspot.streamdock.hotkey.browser.refresh", Quick::Combo(&[W::CONTROL], 82));
quick_action!(BrowserCollectAction, "com.hotspot.streamdock.hotkey.browser.collect", Quick::Combo(&[W::CONTROL], 68));
