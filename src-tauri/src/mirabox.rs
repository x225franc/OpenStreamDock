//! Native support for Mirabox / Ajazz "Stream Dock" devices (N3 family) through `mirajazz`.
//!
//! Input codes of the N3E were captured on real hardware:
//! - LCD keys 1..=6 => 0x01..=0x06, bottom buttons => 0x25, 0x30, 0x31
//! - big knob: press 0x35, twist 0x50 (left) / 0x51 (right)
//! - small left knob: press 0x33, twist 0x90 / 0x91
//! - small right knob: press 0x34, twist 0x60 / 0x61

use crate::events::inbound;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use base64::Engine as _;
use mirajazz::{
	device::{Device, DeviceQuery, list_devices},
	error::MirajazzError,
	state::DeviceStateUpdate,
	types::{DeviceInput, ImageFormat, ImageMirroring, ImageMode, ImageRotation},
};
use tokio::sync::RwLock;

const QUERIES: &[DeviceQuery] = &[DeviceQuery::new(65440, 1, 0x6603, 0x1003)];
const KEYS: usize = 9;
const LCD_KEYS: u8 = 6;
const ENCODERS: usize = 3;

/// Set once the application is quitting: nothing may write to the panels after the disconnect commands, or they wake up dark.
static CLOSING: AtomicBool = AtomicBool::new(false);
static LAST_FOUND: AtomicUsize = AtomicUsize::new(usize::MAX);

static DEVICES: LazyLock<RwLock<HashMap<String, std::sync::Arc<Device>>>> = LazyLock::new(|| RwLock::new(HashMap::new()));

const IMAGE_FORMAT: ImageFormat = ImageFormat {
	mode: ImageMode::JPEG,
	size: (64, 64),
	rotation: ImageRotation::Rot90,
	mirror: ImageMirroring::None,
};

/// Whether a device id belongs to this backend.
pub fn owns(id: &str) -> bool {
	id.starts_with("mb-")
}

fn process_input(code: u8, state: u8) -> Result<DeviceInput, MirajazzError> {
	let pressed = state != 0;
	let button = |index: usize| {
		let mut v = vec![false; KEYS];
		v[index] = pressed;
		Ok(DeviceInput::ButtonStateChange(v))
	};
	let encoder = |index: usize| {
		let mut v = vec![false; ENCODERS];
		v[index] = pressed;
		Ok(DeviceInput::EncoderStateChange(v))
	};
	let twist = |index: usize, ticks: i8| {
		let mut v = vec![0i8; ENCODERS];
		v[index] = ticks;
		Ok(DeviceInput::EncoderTwist(v))
	};
	match code {
		0x01..=0x06 => button(code as usize - 1),
		0x25 => button(6),
		0x30 => button(7),
		0x31 => button(8),
		// Encoder 0: big knob, 1: small left knob, 2: small right knob.
		0x35 => encoder(0),
		0x33 => encoder(1),
		0x34 => encoder(2),
		0x50 => twist(0, -1),
		0x51 => twist(0, 1),
		0x90 => twist(1, -1),
		0x91 => twist(1, 1),
		0x60 => twist(2, -1),
		0x61 => twist(2, 1),
		_ => Ok(DeviceInput::NoData),
	}
}

/// What each LCD key currently shows (a hash of the image sent), so identical updates are not sent again: every send refreshes the panel.
static SHOWN: LazyLock<RwLock<HashMap<(String, u8), u64>>> = LazyLock::new(|| RwLock::new(HashMap::new()));

fn fingerprint(image: Option<&str>) -> u64 {
	use std::hash::{DefaultHasher, Hash, Hasher};
	let mut hasher = DefaultHasher::new();
	image.hash(&mut hasher);
	hasher.finish()
}

/// The devices that show a plugin's background (`setBackground`): their keys belong to the plugin until `stopBackground`.
static BACKGROUND: LazyLock<RwLock<std::collections::HashSet<String>>> = LazyLock::new(|| RwLock::new(std::collections::HashSet::new()));
static BACKGROUND_FRAME: LazyLock<RwLock<HashMap<String, Instant>>> = LazyLock::new(|| RwLock::new(HashMap::new()));
/// Frames faster than this are dropped: each one is six JPEGs over USB, and a faster rate makes the panels flicker.
const BACKGROUND_INTERVAL: Duration = Duration::from_millis(90);

fn encode_key_image(decoded: &image::DynamicImage) -> Result<Vec<u8>, anyhow::Error> {
	let (width, height) = (IMAGE_FORMAT.size.0 as u32, IMAGE_FORMAT.size.1 as u32);
	let small = decoded.resize_exact(width, height, image::imageops::FilterType::Triangle).rotate90();
	let mut jpeg = Vec::new();
	image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(&small.to_rgb8())?;
	Ok(jpeg)
}

/// A plugin's background (Stream Dock's `setBackground`): the picture is spread over the 3 x 2 keys. Stream Dock only does this on devices
/// with one big screen; here each key gets its tile, which makes the games and effects of those plugins usable on this device.
pub async fn set_background(device_id: &str, image: &str) -> Result<(), anyhow::Error> {
	let Some(device) = DEVICES.read().await.get(device_id).cloned() else { return Ok(()) };
	if crate::device_sleep::is_device_sleeping(device_id) {
		return Ok(());
	}
	{
		let mut frames = BACKGROUND_FRAME.write().await;
		if frames.get(device_id).is_some_and(|last| last.elapsed() < BACKGROUND_INTERVAL) {
			return Ok(());
		}
		frames.insert(device_id.to_owned(), Instant::now());
	}
	let data = image.split_once(',').ok_or_else(|| anyhow::anyhow!("background is not a data URL"))?.1;
	let bytes = base64::engine::general_purpose::STANDARD.decode(data)?;
	let decoded = image::load_from_memory(&bytes)?;
	let (columns, rows) = (3u32, 2u32);
	let (tile_width, tile_height) = (decoded.width() / columns, decoded.height() / rows);
	if tile_width == 0 || tile_height == 0 {
		return Ok(());
	}
	BACKGROUND.write().await.insert(device_id.to_owned());
	let jpegs = tokio::task::spawn_blocking(move || -> Result<Vec<(u8, Vec<u8>)>, anyhow::Error> {
		let mut out = Vec::new();
		for row in 0..rows {
			for column in 0..columns {
				let tile = decoded.crop_imm(column * tile_width, row * tile_height, tile_width, tile_height);
				out.push(((row * columns + column) as u8, encode_key_image(&tile)?));
			}
		}
		Ok(out)
	})
	.await??;
	for (position, jpeg) in jpegs {
		device.write_image(position, &jpeg).await?;
	}
	device.flush().await?;
	Ok(())
}

/// The plugin gives the keys back: the profile's own images are drawn again.
pub async fn stop_background(device_id: &str) {
	if !BACKGROUND.write().await.remove(device_id) {
		return;
	}
	BACKGROUND_FRAME.write().await.remove(device_id);
	SHOWN.write().await.retain(|(device, _), _| device != device_id);
	if let Some(app) = crate::APP_HANDLE.get() {
		let _ = crate::events::frontend::profiles::rerender_images(app).await;
	}
}

pub async fn update_image(context: &crate::shared::Context, image: Option<&str>) -> Result<(), anyhow::Error> {
	if BACKGROUND.read().await.contains(&context.device) {
		return Ok(());
	}
	let Some(device) = DEVICES.read().await.get(&context.device).cloned() else { return Ok(()) };
	if context.controller != "Keypad" || context.position >= LCD_KEYS {
		return Ok(());
	}
	// While the panel sleeps it shows nothing: plugins that keep redrawing their keys must not light it up again.
	if crate::device_sleep::is_device_sleeping(&context.device) {
		return Ok(());
	}
	let key = (context.device.clone(), context.position);
	let print = fingerprint(image);
	if SHOWN.read().await.get(&key) == Some(&print) {
		return Ok(());
	}
	let result: Result<(), anyhow::Error> = async {
		if let Some(image) = image {
			let data = image.split_once(',').ok_or_else(|| anyhow::anyhow!("image is not a data URL"))?.1;
			let bytes = base64::engine::general_purpose::STANDARD.decode(data)?;
			let decoded = image::load_from_memory(&bytes)?;
			log::debug!("Mirabox: sending a {}x{} image to key {}", decoded.width(), decoded.height(), context.position);
			// The panels take 64x64 (a size test on hardware: 64 and 72 fit, 80 and above overflow, 60 only fills the top-left corner; 64 was judged the best): shrink with Lanczos, then sharpen
			// a little to counter the blur of such a small screen, and encode at the best JPEG quality.
			let (width, height) = (IMAGE_FORMAT.size.0 as u32, IMAGE_FORMAT.size.1 as u32);
			let small = decoded.resize_exact(width, height, image::imageops::FilterType::Lanczos3).unsharpen(0.6, 1).rotate90();
			let mut jpeg = Vec::new();
			image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 100).encode_image(&small.to_rgb8())?;
			device.write_image(context.position, &jpeg).await?;
		} else {
			device.clear_button_image(context.position).await?;
		}
		device.flush().await?;
		Ok(())
	}
	.await;
	match &result {
		Ok(()) => {
			SHOWN.write().await.insert(key, print);
		}
		Err(error) => log::warn!("Mirabox: failed to update key {}: {error}", context.position),
	}
	result
}

pub async fn clear_screen(id: &str) -> Result<(), anyhow::Error> {
	SHOWN.write().await.retain(|(device, _), _| device != id);
	if let Some(device) = DEVICES.read().await.get(id).cloned() {
		device.clear_all_button_images().await?;
		device.flush().await?;
	}
	Ok(())
}

/// Brightness commands waiting to be sent, per device: (generation, last value applied to the panel).
static BRIGHTNESS: LazyLock<RwLock<HashMap<String, (u64, Option<u8>)>>> = LazyLock::new(|| RwLock::new(HashMap::new()));

/// Dragging the settings slider fires a command per pixel, and the panel flickers on each one. Only the value the slider
/// rests on is sent (after a short pause), and a value the panel already shows is not sent again.
pub async fn set_brightness(id: &str, brightness: u8) {
	let generation = {
		let mut pending = BRIGHTNESS.write().await;
		let entry = pending.entry(id.to_owned()).or_insert((0, None));
		entry.0 += 1;
		entry.0
	};
	let id = id.to_owned();
	tokio::spawn(async move {
		tokio::time::sleep(Duration::from_millis(80)).await;
		{
			let pending = BRIGHTNESS.read().await;
			match pending.get(&id) {
				Some((current, applied)) if *current == generation && *applied != Some(brightness) => {}
				_ => return,
			}
		}
		let Some(device) = DEVICES.read().await.get(&id).cloned() else { return };
		log::debug!("Mirabox: brightness {brightness}%");
		match device.set_brightness(brightness.clamp(0, 100)).await {
			Ok(()) => {
				if let Some(entry) = BRIGHTNESS.write().await.get_mut(&id) {
					entry.1 = Some(brightness);
				}
			}
			Err(error) => log::warn!("Mirabox: failed to set the brightness: {error}"),
		}
	});
}

pub async fn reset_devices() {
	SHOWN.write().await.clear();
	let devices: Vec<_> = DEVICES.read().await.values().cloned().collect();
	for device in devices {
		let _ = device.reset().await;
		let _ = device.flush().await;
	}
}

/// Bumped after the computer resumes: every device is then opened again and redrawn.
static RESUMED: LazyLock<tokio::sync::watch::Sender<u32>> = LazyLock::new(|| tokio::sync::watch::channel(0).0);
static LAST_RESUME: LazyLock<std::sync::Mutex<Option<Instant>>> = LazyLock::new(|| std::sync::Mutex::new(None));

/// After a suspend or a hibernation the panel has restarted on its boot wallpaper while our handle and our record of what each key
/// shows still describe the old state, so identical images are never sent again. Open the device anew and redraw everything.
pub async fn resume() {
	{
		let mut last = LAST_RESUME.lock().unwrap();
		// The power event and the clock check both report the same resume.
		if last.is_some_and(|at| at.elapsed() < Duration::from_secs(20)) {
			return;
		}
		*last = Some(Instant::now());
	}
	log::info!("Mirabox: the computer resumed, reopening the devices");
	// The USB device needs a few seconds to start; drawing earlier gets painted over by its boot wallpaper.
	tokio::time::sleep(Duration::from_secs(4)).await;
	RESUMED.send_modify(|count| *count = count.wrapping_add(1));
}

/// Windows does not always deliver the resume event (hibernation): a wall clock that jumps ahead means the computer was stopped.
pub async fn watch_for_resume() {
	let step = Duration::from_secs(3);
	loop {
		let before = std::time::SystemTime::now();
		tokio::time::sleep(step).await;
		if before.elapsed().is_ok_and(|elapsed| elapsed > step + Duration::from_secs(20)) {
			resume().await;
		}
	}
}

/// Opens the device again (up to six tries, one second apart), or None when it is really gone.
async fn reopen(serial: &str) -> Option<std::sync::Arc<Device>> {
	for attempt in 1..=6 {
		tokio::time::sleep(Duration::from_secs(1)).await;
		let Ok(found) = list_devices(QUERIES).await else { continue };
		let Some(info) = found.into_iter().find(|info| info.serial_number.as_deref() == Some(serial)) else { continue };
		match Device::connect(&info, 3, KEYS, ENCODERS).await {
			Ok(device) => return Some(std::sync::Arc::new(device)),
			Err(error) => log::warn!("Mirabox: reopening the device failed (try {attempt}/6): {error:?}"),
		}
	}
	None
}

async fn run(device: std::sync::Arc<Device>, device_id: String) {
	let serial = device_id.trim_start_matches("mb-");
	let serial_suffix = serial[serial.len().saturating_sub(4)..].to_owned();
	DEVICES.write().await.insert(device_id.clone(), device.clone());
	let _ = clear_screen(&device_id).await;
	// A freshly connected panel can stay dark (Stream Dock leaves it asleep or at 0%): apply the saved brightness explicitly.
	let settings = crate::store::get_settings();
	KNOB_BOOST.store(settings.value.knob_boost, Ordering::Relaxed);
	let saved = settings.value.brightness;
	set_brightness(&device_id, if saved == 0 { 100 } else { saved }).await;

	let registered = inbound::devices::register_device(
		"",
		inbound::PayloadEvent {
			payload: crate::shared::DeviceInfo {
				id: device_id.clone(),
				plugin: String::new(),
				name: format!("N3 E _{}", &serial_suffix),
				rows: 3,
				columns: 3,
				encoders: ENCODERS as u8,
				touchpoints: 0,
				infobars: 0,
				r#type: 0,
			},
		},
	)
	.await;
	log::info!("Mirabox {device_id}: registered = {:?}", registered.as_ref().map(|_| ()).map_err(|e| e.to_string()));
	if let Err(error) = registered {
		log::warn!("Failed to register Mirabox device: {error}");
		DEVICES.write().await.remove(&device_id);
		return;
	}

	// The handle can be aborted by Windows without the device leaving the bus (no plug / unplug event is logged): the device is then
	// reopened in place. Deregistering it made the whole interface show "No devices detected" until the next scan found it again.
	let mut device = device;
	loop {
		let mut lost = false;
		let keepalive = {
			let device = device.clone();
			tokio::spawn(async move {
				loop {
					tokio::time::sleep(Duration::from_secs(10)).await;
					if CLOSING.load(Ordering::Acquire) || device.keep_alive().await.is_err() {
						break;
					}
				}
			})
		};

		let press = |position| inbound::PayloadEvent {
			payload: inbound::devices::PressPayload { device: device_id.clone(), position },
		};
		let ticks = |position, ticks: i8| inbound::PayloadEvent {
			payload: inbound::devices::TicksPayload {
				device: device_id.clone(),
				position,
				ticks: ticks.into(),
			},
		};

		// The reports are read by a task of their own that never gives up a read halfway: reading with a timeout drops the pending
		// read every 250 ms, and a knob turn arriving at that moment was lost (the knobs answered "sometimes fast, sometimes not").
		// A single failed read no longer disconnects the device either: it used to deregister it at once, so the whole interface
		// showed "nothing connected" for a moment until the next scan found it again.
		// What each knob did last: turning keeps its direction for a moment (see `boosted_ticks`).
		let mut last_twist: [Option<(Instant, i8)>; ENCODERS] = [None; ENCODERS];
		let reader = std::sync::Arc::new(device.get_reader(process_input));
		let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<Vec<DeviceStateUpdate>, String>>();
		let reader_task = {
			let device_id = device_id.clone();
			tokio::spawn(async move {
				let mut failures = 0u32;
				loop {
					match reader.read(None).await {
						Ok(updates) => {
							failures = 0;
							if !updates.is_empty() && tx.send(Ok(updates)).is_err() {
								break;
							}
						}
						Err(error) => {
							failures += 1;
							log::warn!("Mirabox {device_id}: read failed ({failures}/5): {error}");
							if failures >= 5 {
								let _ = tx.send(Err(error.to_string()));
								break;
							}
							tokio::time::sleep(Duration::from_millis(60)).await;
						}
					}
				}
			})
		};
		let mut resumed = RESUMED.subscribe();
		loop {
			let received = tokio::select! {
				received = rx.recv() => match received {
					Some(received) => received,
					None => break,
				},
				_ = resumed.changed() => {
					lost = true;
					break;
				}
			};
			let updates = match received {
				Ok(updates) => updates,
				Err(error) => {
					log::warn!("Mirabox {device_id}: the device stopped answering ({error}), reopening it");
					lost = true;
					break;
				}
			};
			for update in updates {
				if let Err(error) = match update {
					DeviceStateUpdate::ButtonDown(key) => inbound::devices::key_down(press(key)).await,
					DeviceStateUpdate::ButtonUp(key) => inbound::devices::key_up(press(key)).await,
					DeviceStateUpdate::EncoderDown(dial) => inbound::devices::encoder_down(press(dial)).await,
					DeviceStateUpdate::EncoderUp(dial) => inbound::devices::encoder_up(press(dial)).await,
					DeviceStateUpdate::EncoderTwist(dial, t) => {
						let boost = KNOB_BOOST.load(Ordering::Relaxed);
						let counted = boosted_ticks(last_twist.get_mut(dial as usize), t, boost, Instant::now());
						inbound::devices::encoder_change(ticks(dial, counted)).await
					}
				} {
					log::warn!("Failed to process Mirabox event {update:?}: {error}");
				}
			}
		}

		reader_task.abort();
		keepalive.abort();
		if !lost || CLOSING.load(Ordering::Acquire) {
			break;
		}
		let Some(reopened) = reopen(serial).await else { break };
		log::info!("Mirabox {device_id}: reopened");
		// Remove whatever the firmware painted while starting.
		let _ = reopened.clear_all_button_images().await;
		let _ = reopened.flush().await;
		device = reopened;
		DEVICES.write().await.insert(device_id.clone(), device.clone());
		SHOWN.write().await.retain(|(id, _), _| id != &device_id);
		BRIGHTNESS.write().await.remove(&device_id);
		let brightness = crate::store::get_settings().value.brightness;
		set_brightness(&device_id, if crate::device_sleep::is_device_sleeping(&device_id) { 0 } else if brightness == 0 { 100 } else { brightness }).await;
		if let Some(app) = crate::APP_HANDLE.get() {
			let _ = crate::events::frontend::profiles::rerender_images(app).await;
		}
	}
	DEVICES.write().await.remove(&device_id);
	let _ = inbound::devices::deregister_device("", inbound::PayloadEvent { payload: device_id }).await;
}

/// A knob turned fast makes the device send only one report out of two or three (measured: 22 reports for 60 turns). While the same
/// knob keeps going in the same direction, a report therefore counts for `boost` turns; the first report after a pause counts for one,
/// so a single deliberate click stays exact.
const KNOB_STREAK: Duration = Duration::from_millis(1200);

/// The knob compensation setting, kept here because reading the settings file for every knob report was slow.
pub static KNOB_BOOST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(3);

fn boosted_ticks(last: Option<&mut Option<(Instant, i8)>>, direction: i8, boost: u8, now: Instant) -> i8 {
	let boost = boost.clamp(1, 8) as i8;
	let sign = if direction < 0 { -1 } else { 1 };
	let Some(last) = last else { return direction };
	let continuing = matches!(*last, Some((at, previous)) if previous == sign && now.duration_since(at) <= KNOB_STREAK);
	*last = Some((now, sign));
	if continuing { sign * boost } else { sign }
}

/// Whether a Mirabox device is registered.
pub async fn any_connected() -> bool {
	!DEVICES.read().await.is_empty()
}

/// Attempt to initialise all connected Mirabox devices.
pub async fn initialise_devices() {
	let found = match list_devices(QUERIES).await {
		Ok(found) => found,
		Err(error) => {
			log::warn!("Failed to enumerate Mirabox devices: {error:?}");
			return;
		}
	};
	// The scan runs every few seconds to catch a device being plugged in: say something only when the count changes.
	if LAST_FOUND.swap(found.len(), Ordering::Relaxed) != found.len() {
		log::info!("Mirabox: {} device(s) found", found.len());
	}
	for info in found {
		let Some(serial) = info.serial_number.clone() else { continue };
		let device_id = format!("mb-{serial}");
		if DEVICES.read().await.contains_key(&device_id) {
			continue;
		}
		match Device::connect(&info, 3, KEYS, ENCODERS).await {
			Ok(device) => {
				tokio::spawn(run(std::sync::Arc::new(device), device_id));
			}
			Err(error) => log::warn!("Failed to connect to Mirabox device: {error:?}"),
		}
	}
}

/// Largest logo Stream Dock accepts (0x7f800 bytes); bigger files are refused by its uploader too.
const MAX_LOGO_BYTES: usize = 0x7f800;
/// The boot logo is a 320x240 picture.
const LOGO_SIZE: (u32, u32) = (320, 240);
/// Report payload size for protocol v2+ devices (we connect with protocol 3).
const PACKET_SIZE: usize = 1024;

/// Replace the picture the device shows at power-up. Stream Dock's protocol (decompiled from SDLibrary1.dll):
/// `CRT\0\0 LOG <u32 big-endian size> <flag>`, then the JPEG in packet-sized reports, then `STP`.
pub async fn set_boot_logo(id: &str, image: &str) -> Result<(), anyhow::Error> {
	use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage};

	let device = DEVICES.read().await.get(id).cloned().ok_or_else(|| anyhow::anyhow!("device {id} is not connected"))?;
	let data = image.split_once(',').ok_or_else(|| anyhow::anyhow!("image is not a data URL"))?.1;
	let bytes = base64::engine::general_purpose::STANDARD.decode(data)?;
	// Whatever the source size, scale it to cover 320x240 and crop the overflow.
	let picture = image::load_from_memory(&bytes)?.resize_to_fill(LOGO_SIZE.0, LOGO_SIZE.1, FilterType::Lanczos3);
	// The panel is mounted rotated: key images need Rot90, so the boot logo is sent the same way.
	let picture = DynamicImage::ImageRgb8(picture.rotate90().to_rgb8());

	let mut jpeg = Vec::new();
	for quality in [90u8, 80, 70, 60, 50] {
		jpeg.clear();
		JpegEncoder::new_with_quality(&mut jpeg, quality).encode_image(&picture)?;
		if jpeg.len() <= MAX_LOGO_BYTES {
			break;
		}
	}
	if jpeg.len() > MAX_LOGO_BYTES {
		anyhow::bail!("the logo is too large even after compression");
	}
	log::info!("Mirabox: uploading a {}-byte boot logo", jpeg.len());

	let mut header = vec![0x00, b'C', b'R', b'T', 0x00, 0x00, b'L', b'O', b'G'];
	header.extend((jpeg.len() as u32).to_be_bytes());
	header.push(0x01);
	device.write_extended_data(&mut header).await?;

	for chunk in jpeg.chunks(PACKET_SIZE) {
		let mut report = Vec::with_capacity(PACKET_SIZE + 1);
		report.push(0x00);
		report.extend_from_slice(chunk);
		report.resize(PACKET_SIZE + 1, 0);
		device.write_data(&report).await?;
	}

	let mut finish = vec![0x00, b'C', b'R', b'T', 0x00, 0x00, b'S', b'T', b'P'];
	device.write_extended_data(&mut finish).await?;
	Ok(())
}

/// Diagnostic: draws a frame-and-diagonals pattern on each LCD key, every key at a different size, so a photo shows which size fits.
pub async fn key_image_test(id: &str) -> Result<(), anyhow::Error> {
	use image::{DynamicImage, Rgb, RgbImage};

	let device = DEVICES.read().await.get(id).cloned().ok_or_else(|| anyhow::anyhow!("device {id} is not connected"))?;
	const SIZES: [u32; 6] = [60, 64, 72, 80, 85, 96];
	for (key, size) in SIZES.into_iter().enumerate() {
		let mut picture = RgbImage::from_pixel(size, size, Rgb([0, 0, 0]));
		for i in 0..size {
			for t in 0..2 {
				for (x, y) in [(i, t), (i, size - 1 - t), (t, i), (size - 1 - t, i)] {
					picture.put_pixel(x, y, Rgb([255, 255, 255]));
				}
			}
			picture.put_pixel(i, i, Rgb([0, 255, 0]));
			picture.put_pixel(size - 1 - i, i, Rgb([0, 255, 0]));
		}
		// Red marker top-left (before rotation), blue marker bottom-right: tells orientation.
		for y in 4..14 {
			for x in 4..14 {
				picture.put_pixel(x, y, Rgb([255, 0, 0]));
				picture.put_pixel(size - 1 - x, size - 1 - y, Rgb([0, 120, 255]));
			}
		}
		let format = ImageFormat { size: (size as usize, size as usize), ..IMAGE_FORMAT };
		device.set_button_image(key as u8, format, DynamicImage::ImageRgb8(picture)).await?;
	}
	device.flush().await?;
	// The test bypasses the cache of what each key shows: forget it so the next real update is sent.
	SHOWN.write().await.retain(|(device, _), _| device != id);
	Ok(())
}

/// What Stream Dock does when it quits (`SDDevice::~SDDevice` in SDLibrary1.dll): the disconnect command (`CLE` with the `DC` flag),
/// then `HAN`, and only then it closes the device. The device hands the screens back to its firmware, which keeps showing the boot
/// logo. Sending only the first command makes the logo appear and then go dark again; sending neither leaves the last pictures.
pub async fn disconnect_all() {
	// From now on nothing may touch the panels: new image, brightness and keep-alive requests find no device, and the
	// plugins that are being stopped cannot redraw their keys behind the disconnect command.
	CLOSING.store(true, Ordering::Release);
	let devices: Vec<_> = DEVICES.write().await.drain().map(|(_, device)| device).collect();
	// Let a write that was already in flight finish before the disconnect commands go out.
	tokio::time::sleep(Duration::from_millis(150)).await;
	for device in &devices {
		if let Err(error) = device.shutdown().await {
			log::warn!("Mirabox: failed to send the disconnect commands: {error}");
		}
	}
	SHOWN.write().await.clear();
	// Give the reports time to leave the host before the process (and its HID handles) goes away.
	if !devices.is_empty() {
		tokio::time::sleep(Duration::from_millis(400)).await;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_knob_turned_continuously_counts_more_but_a_single_click_stays_exact() {
		let start = Instant::now();
		let mut last = None;
		// First click after a pause: exact.
		assert_eq!(boosted_ticks(Some(&mut last), 1, 3, start), 1);
		// The next report within the streak: boosted.
		assert_eq!(boosted_ticks(Some(&mut last), 1, 3, start + Duration::from_millis(800)), 3);
		assert_eq!(boosted_ticks(Some(&mut last), 1, 3, start + Duration::from_millis(1600)), 3);
		// A change of direction restarts the streak.
		assert_eq!(boosted_ticks(Some(&mut last), -1, 3, start + Duration::from_millis(2000)), -1);
		assert_eq!(boosted_ticks(Some(&mut last), -1, 3, start + Duration::from_millis(2500)), -3);
		// A pause longer than the streak does too.
		assert_eq!(boosted_ticks(Some(&mut last), -1, 3, start + Duration::from_millis(5000)), -1);
	}

	#[test]
	fn a_boost_of_one_changes_nothing() {
		let start = Instant::now();
		let mut last = None;
		for step in 0..5 {
			assert_eq!(boosted_ticks(Some(&mut last), 1, 1, start + Duration::from_millis(step * 300)), 1);
		}
	}

	#[test]
	fn an_unknown_knob_is_left_alone() {
		assert_eq!(boosted_ticks(None, -1, 3, Instant::now()), -1);
	}
}
