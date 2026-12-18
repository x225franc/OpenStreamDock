//! Stream Dock's Audio Player: "Play Audio" and "Stop Audio".
//! Settings of Play Audio (read from `SDActionCanvasWidget::startAudioPlay`): `path` (audio file), `volume` (0-100),
//! `actionType` (0 = play / pause, 1 = loop / stop). The key shows its second state while the sound is playing.

use std::fs::File;
use std::io::BufReader;
use std::sync::{LazyLock, Mutex, mpsc};
use std::time::Duration;

use openaction::*;
use rodio::{Decoder, OutputStream, Sink, Source};
use serde::{Deserialize, Serialize};

enum Command {
	Play { path: String, volume: f32, looped: bool, toggle_pause: bool },
	Stop,
}

/// Whether a sound is currently playing (not paused), so the key can follow it.
static PLAYING: LazyLock<Mutex<bool>> = LazyLock::new(|| Mutex::new(false));

/// The audio output must stay on the thread that opened it, so one thread owns it and receives commands.
static PLAYER: LazyLock<mpsc::Sender<Command>> = LazyLock::new(|| {
	let (sender, receiver) = mpsc::channel::<Command>();
	std::thread::spawn(move || {
		let Ok(stream) = rodio::OutputStreamBuilder::open_default_stream() else {
			log::warn!("No audio output device available");
			return;
		};
		let _keep_alive: &OutputStream = &stream;
		let mut sink: Option<Sink> = None;
		loop {
			match receiver.recv_timeout(Duration::from_millis(200)) {
				Ok(Command::Play { path, volume, looped, toggle_pause }) => {
					if let Some(current) = sink.as_ref().filter(|s| !s.empty()) {
						if looped || toggle_pause {
							if looped {
								current.stop();
							} else if current.is_paused() {
								current.play();
							} else {
								current.pause();
							}
							if looped {
								sink = None;
							}
							*PLAYING.lock().unwrap() = sink.as_ref().is_some_and(|s| !s.is_paused() && !s.empty());
							continue;
						}
						current.stop();
					}
					let source = File::open(&path).ok().and_then(|file| Decoder::try_from(BufReader::new(file)).ok());
					let Some(source) = source else {
						log::warn!("Cannot play {path}");
						continue;
					};
					let new_sink = Sink::connect_new(stream.mixer());
					new_sink.set_volume(volume);
					if looped {
						new_sink.append(source.repeat_infinite());
					} else {
						new_sink.append(source);
					}
					sink = Some(new_sink);
					*PLAYING.lock().unwrap() = true;
				}
				Ok(Command::Stop) => {
					if let Some(current) = sink.take() {
						current.stop();
					}
					*PLAYING.lock().unwrap() = false;
				}
				Err(mpsc::RecvTimeoutError::Timeout) => {
					if sink.as_ref().is_some_and(Sink::empty) {
						sink = None;
						*PLAYING.lock().unwrap() = false;
					}
				}
				Err(mpsc::RecvTimeoutError::Disconnected) => return,
			}
		}
	});
	sender
});

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct PlaySettings {
	path: String,
	volume: Option<f32>,
	#[serde(rename = "actionType")]
	action_type: i64,
}

/// Keeps the key's picture in step with the sound: second state while playing, first state otherwise.
async fn follow(instance_id: InstanceId) {
	let mut last = None;
	for _ in 0..4000 {
		tokio::time::sleep(Duration::from_millis(250)).await;
		let playing = *PLAYING.lock().unwrap();
		if last != Some(playing)
			&& let Some(instance) = get_instance(instance_id.clone()).await
		{
			let _ = instance.set_state(u16::from(playing)).await;
			last = Some(playing);
		}
		if !playing && last == Some(false) {
			return;
		}
	}
}

pub struct PlayAudioAction;
#[async_trait]
impl Action for PlayAudioAction {
	const UUID: &'static str = "com.hotspot.streamdock.soundboard.playaudio";
	type Settings = PlaySettings;

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		if settings.path.trim().is_empty() {
			return Ok(());
		}
		let volume = settings.volume.unwrap_or(100.0).clamp(0.0, 100.0) / 100.0;
		let looped = settings.action_type == 1;
		let _ = PLAYER.send(Command::Play { path: settings.path.trim().to_owned(), volume, looped, toggle_pause: !looped });
		tokio::spawn(follow(instance.instance_id.clone()));
		Ok(())
	}
}

pub struct StopAudioAction;
#[async_trait]
impl Action for StopAudioAction {
	const UUID: &'static str = "com.hotspot.streamdock.soundboard.stopaudioplay";
	type Settings = serde_json::Value;

	async fn key_down(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		let _ = PLAYER.send(Command::Stop);
		Ok(())
	}
}
