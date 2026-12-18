//! Native support for Mirabox / Ajazz "Stream Dock" devices (N3 family) through `mirajazz`.
//!
//! Input codes of the N3E were captured on real hardware:
//! - LCD keys 1..=6 => 0x01..=0x06, bottom buttons => 0x25, 0x30, 0x31
//! - big knob: press 0x35, twist 0x50 (left) / 0x51 (right)
//! - small left knob: press 0x33, twist 0x90 / 0x91
//! - small right knob: press 0x34, twist 0x60 / 0x61

use crate::events::inbound;

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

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

pub async fn update_image(context: &crate::shared::Context, image: Option<&str>) -> Result<(), anyhow::Error> {
	let Some(device) = DEVICES.read().await.get(&context.device).cloned() else { return Ok(()) };
	if context.controller != "Keypad" || context.position >= LCD_KEYS {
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
		tokio::time::sleep(Duration::from_millis(250)).await;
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

async fn run(device: std::sync::Arc<Device>, device_id: String) {
	let serial = device_id.trim_start_matches("mb-");
	let serial_suffix = serial[serial.len().saturating_sub(4)..].to_owned();
	DEVICES.write().await.insert(device_id.clone(), device.clone());
	let _ = clear_screen(&device_id).await;
	// A freshly connected panel can stay dark (Stream Dock leaves it asleep or at 0%): apply the saved brightness explicitly.
	let saved = crate::store::get_settings().value.brightness;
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

	let keepalive = {
		let device = device.clone();
		tokio::spawn(async move {
			loop {
				tokio::time::sleep(Duration::from_secs(10)).await;
				if device.keep_alive().await.is_err() {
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

	let reader = device.get_reader(process_input);
	loop {
		let updates = match reader.read(Some(Duration::from_millis(250))).await {
			Ok(updates) => updates,
			Err(_) => break,
		};
		for update in updates {
			if let Err(error) = match update {
				DeviceStateUpdate::ButtonDown(key) => inbound::devices::key_down(press(key)).await,
				DeviceStateUpdate::ButtonUp(key) => inbound::devices::key_up(press(key)).await,
				DeviceStateUpdate::EncoderDown(dial) => inbound::devices::encoder_down(press(dial)).await,
				DeviceStateUpdate::EncoderUp(dial) => inbound::devices::encoder_up(press(dial)).await,
				DeviceStateUpdate::EncoderTwist(dial, t) => inbound::devices::encoder_change(ticks(dial, t)).await,
			} {
				log::warn!("Failed to process Mirabox event {update:?}: {error}");
			}
		}
	}

	keepalive.abort();
	DEVICES.write().await.remove(&device_id);
	let _ = inbound::devices::deregister_device("", inbound::PayloadEvent { payload: device_id }).await;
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
	log::info!("Mirabox: {} device(s) found", found.len());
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
