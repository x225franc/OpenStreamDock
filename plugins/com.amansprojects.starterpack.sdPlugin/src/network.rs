//! Stream Dock's "UDP" action (plugin "Network") and the vMix shortcut action.

use openaction::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct UdpSettings {
	#[serde(rename = "networkIP")]
	ip: String,
	#[serde(rename = "networkPort")]
	port: String,
	#[serde(rename = "networkPacket")]
	packet: String,
}

/// Sends the text of "Data" as one UDP datagram to IP address and port. (In Stream Dock's executable the three fields exist with their
/// own screen but no code reads them to send anything: this is what the fields are for.)
pub struct UdpAction;
#[async_trait]
impl Action for UdpAction {
	const UUID: &'static str = "com.hotspot.streamdock.network.udp";
	type Settings = UdpSettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		let (ip, port, packet) = (settings.ip.trim().to_owned(), settings.port.trim().to_owned(), settings.packet.clone());
		if ip.is_empty() || port.is_empty() {
			return Ok(());
		}
		let result = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
			let port: u16 = port.parse().map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "the port is not a number"))?;
			let socket = std::net::UdpSocket::bind("0.0.0.0:0")?;
			socket.send_to(packet.as_bytes(), (ip.as_str(), port))?;
			Ok(())
		})
		.await;
		match result {
			Ok(Ok(())) => {}
			Ok(Err(error)) => log::warn!("UDP: {error}"),
			Err(error) => log::warn!("UDP task failed: {error}"),
		}
		Ok(())
	}
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct VmixSettings {
	#[serde(rename = "shortcutIdx")]
	index: i64,
}

/// vMix shortcut: sends the key vMix has bound to the chosen function. The 13 choices are the keys 1-9, 0, A, B and H, as in Stream Dock
/// (`performAction`: `sendKey` with `getvMixShortcutActionIndex`). Stream Dock also installs a plugin into vMix that binds those keys.
pub struct VmixShortcutAction;
#[async_trait]
impl Action for VmixShortcutAction {
	const UUID: &'static str = "com.hotspot.streamdock.vmix.shortcut";
	type Settings = VmixSettings;

	async fn key_down(&self, _instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		let key: u16 = match settings.index {
			0..=8 => 0x31 + settings.index as u16,
			9 => 0x30,
			10 => 0x41,
			11 => 0x42,
			12 => 0x48,
			_ => return Ok(()),
		};
		crate::winkeys::send(vec![], Some(key), false).await;
		Ok(())
	}
}
