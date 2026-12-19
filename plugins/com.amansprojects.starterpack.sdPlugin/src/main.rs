mod audio;
mod device_brightness;
mod input_simulation;
mod network;
mod open_url;
mod quick;
mod winkeys;
mod run_command;
mod switch_profile;
mod system_media;
mod toolbox;

use std::sync::{OnceLock, RwLock};

use openaction::*;

#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
#[serde(default)]
pub struct GlobalSettings {
	#[serde(rename = "enigoRestoreToken")]
	pub enigo_restore_token: Option<String>,
}

pub fn current_settings() -> &'static RwLock<GlobalSettings> {
	static SETTINGS: OnceLock<RwLock<GlobalSettings>> = OnceLock::new();
	SETTINGS.get_or_init(|| RwLock::new(GlobalSettings::default()))
}

struct GlobalEventHandler;
#[async_trait]
impl global_events::GlobalEventHandler for GlobalEventHandler {
	async fn plugin_ready(&self) -> OpenActionResult<()> {
		get_global_settings().await
	}

	async fn did_receive_global_settings(
		&self,
		event: global_events::DidReceiveGlobalSettingsEvent,
	) -> OpenActionResult<()> {
		*current_settings().write().unwrap() =
			serde_json::from_value(event.payload.settings).unwrap_or_default();

		Ok(())
	}

	async fn device_did_connect(
		&self,
		_event: global_events::DeviceDidConnectEvent,
	) -> OpenActionResult<()> {
		switch_profile::update_devices().await
	}

	async fn device_did_disconnect(
		&self,
		_event: global_events::DeviceDidDisconnectEvent,
	) -> OpenActionResult<()> {
		switch_profile::update_devices().await
	}
}

#[tokio::main]
async fn main() -> OpenActionResult<()> {
	{
		use simplelog::*;
		if let Err(error) = TermLogger::init(
			LevelFilter::Debug,
			Config::default(),
			TerminalMode::Stdout,
			ColorChoice::Never,
		) {
			eprintln!("Logger initialization failed: {}", error);
		}
	}

	global_events::set_global_event_handler(&GlobalEventHandler);
	register_action(device_brightness::DeviceBrightnessAction).await;
	register_action(input_simulation::InputSimulationAction).await;
	register_action(open_url::OpenUrlAction).await;
	register_action(run_command::RunCommandAction).await;
	register_action(switch_profile::SwitchProfileAction).await;
	register_action(system_media::SystemVolumeAction).await;
	register_action(system_media::MultimediaAction).await;
	register_action(audio::PlayAudioAction).await;
	register_action(audio::StopAudioAction).await;
	register_action(toolbox::HotkeyAction).await;
	register_action(toolbox::HotkeySwitchAction).await;
	register_action(toolbox::TextAction).await;
	register_action(toolbox::WebsiteAction).await;
	register_action(network::UdpAction).await;
	register_action(network::VmixShortcutAction).await;
	register_action(toolbox::OpenAction).await;
	register_action(toolbox::OpenAppsAction).await;
	register_action(toolbox::CloseAction).await;
	register_action(toolbox::PasswordAction).await;
	register_action(toolbox::SuperHotkeyAction).await;
	register_action(toolbox::MouseEventAction).await;
	register_action(quick::CalculatorAction).await;
	register_action(quick::MailAction).await;
	register_action(quick::MusicAction).await;
	register_action(quick::HomePageAction).await;
	register_action(quick::ControlPanelAction).await;
	register_action(quick::EmoticonsAction).await;
	register_action(quick::NotificationAction).await;
	register_action(quick::TaskManagerAction).await;
	register_action(quick::SearchBarAction).await;
	register_action(quick::SleepAction).await;
	register_action(quick::MicrophoneAction).await;
	register_action(quick::SwitchScreenAction).await;
	register_action(quick::SpeechRecognitionAction).await;
	register_action(quick::DisplayDesktopAction).await;
	register_action(quick::MuteAction).await;
	register_action(quick::VolumeDownAction).await;
	register_action(quick::VolumeUpAction).await;
	register_action(quick::BrowserBackAction).await;
	register_action(quick::BrowserForwardAction).await;
	register_action(quick::BrowserRefreshAction).await;
	register_action(quick::BrowserCollectAction).await;

	run(std::env::args().collect()).await
}
