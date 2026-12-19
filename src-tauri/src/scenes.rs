//! Export and import of scenes.
//!
//! A scene is a profile together with its pages ("Name", or "Name/Page 1", "Name/Page 2", ...). Profiles are stored on disk in a portable
//! form (no device or profile names inside, image paths relative to the profile), so a scene is exported by copying its files into a zip:
//!
//! ```text
//! scene.json                      {"app": "OpenStreamDock", "format": 1, "name": "Basic", "members": ["Page 1", "Page 2"]}
//! members/<member>/profile.json   the profile file ("scene" for a scene without pages, "Page N" for a page)
//! members/<member>/images/...     the images the profile's keys use
//! ```
//!
//! Importing never overwrites anything: a name that is already taken becomes "Name 2", "Name 3", ...

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, command};
use tauri_plugin_dialog::{DialogExt, FilePath};
use zip::write::FileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::events::frontend::Error;

const APP: &str = "OpenStreamDock";
const FORMAT: u32 = 1;
/// The member of a scene that has no pages.
const PLAIN: &str = "scene";

#[derive(Serialize, Deserialize)]
struct Manifest {
	app: String,
	format: u32,
	name: String,
	members: Vec<String>,
}

/// A scene name becomes a file name: no separators, no `..`, not empty.
fn is_safe_name(name: &str) -> bool {
	let name = name.trim();
	!name.is_empty() && name.len() <= 120 && name != "." && name != ".." && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0'])
}

/// "Page 3" -> Some(3).
fn page_number(member: &str) -> Option<u32> {
	member.strip_prefix("Page ").and_then(|n| n.parse().ok())
}

fn is_member(member: &str) -> bool {
	member == PLAIN || page_number(member).is_some()
}

fn profile_file(config: &Path, device: &str, scene: &str, member: &str) -> PathBuf {
	let dir = config.join("profiles").join(device);
	if member == PLAIN { dir.join(format!("{scene}.json")) } else { dir.join(scene).join(format!("{member}.json")) }
}

fn images_dir(config: &Path, device: &str, scene: &str, member: &str) -> PathBuf {
	let dir = config.join("images").join(device);
	if member == PLAIN { dir.join(scene) } else { dir.join(scene).join(member) }
}

/// The members a scene has on disk: `scene` and/or `Page N`, pages in order.
fn members(config: &Path, device: &str, scene: &str) -> Vec<String> {
	let mut found = vec![];
	if profile_file(config, device, scene, PLAIN).is_file() {
		found.push(PLAIN.to_owned());
	}
	let mut pages = vec![];
	if let Ok(entries) = fs::read_dir(config.join("profiles").join(device).join(scene)) {
		for entry in entries.flatten() {
			let name = entry.file_name().to_string_lossy().into_owned();
			if let Some(stem) = name.strip_suffix(".json")
				&& let Some(number) = page_number(stem)
				&& entry.path().is_file()
			{
				pages.push(number);
			}
		}
	}
	pages.sort_unstable();
	found.extend(pages.into_iter().map(|n| format!("Page {n}")));
	found
}

fn scene_exists(config: &Path, device: &str, scene: &str) -> bool {
	let dir = config.join("profiles").join(device);
	dir.join(format!("{scene}.json")).exists() || dir.join(scene).exists()
}

/// Every file below `dir`, as paths relative to it.
fn files_below(dir: &Path) -> Vec<PathBuf> {
	fn walk(base: &Path, current: &Path, out: &mut Vec<PathBuf>) {
		if let Ok(entries) = fs::read_dir(current) {
			for entry in entries.flatten() {
				let path = entry.path();
				if path.is_dir() {
					walk(base, &path, out);
				} else if let Ok(relative) = path.strip_prefix(base) {
					out.push(relative.to_path_buf());
				}
			}
		}
	}
	let mut out = vec![];
	walk(dir, dir, &mut out);
	out
}

fn slash(path: &Path) -> String {
	path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

pub fn write_scene(config: &Path, device: &str, scene: &str, out: &Path) -> anyhow::Result<()> {
	if !is_safe_name(scene) {
		bail!("invalid scene name");
	}
	let members = members(config, device, scene);
	if members.is_empty() {
		bail!("scene \"{scene}\" not found");
	}

	let options = FileOptions::<()>::default().compression_method(zip::CompressionMethod::Deflated);
	let mut zip = ZipWriter::new(fs::File::create(out)?);
	let manifest = Manifest { app: APP.to_owned(), format: FORMAT, name: scene.to_owned(), members: members.clone() };
	zip.start_file("scene.json", options)?;
	zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;

	for member in &members {
		zip.start_file(format!("members/{member}/profile.json"), options)?;
		zip.write_all(&fs::read(profile_file(config, device, scene, member))?)?;

		let images = images_dir(config, device, scene, member);
		for relative in files_below(&images) {
			// A scene without pages shares its image folder with nothing else, but a "Page N" folder could sit inside it: skip those.
			if member == PLAIN && relative.components().next().is_some_and(|c| page_number(&c.as_os_str().to_string_lossy()).is_some()) {
				continue;
			}
			zip.start_file(format!("members/{member}/images/{}", slash(&relative)), options)?;
			zip.write_all(&fs::read(images.join(&relative))?)?;
		}
	}
	zip.finish()?;
	Ok(())
}

/// Imports the scene in `archive` for `device`. Returns the name it was given.
pub fn read_scene(config: &Path, device: &str, archive: &Path) -> anyhow::Result<String> {
	let mut zip = ZipArchive::new(fs::File::open(archive)?).context("this file is not a scene export")?;

	let manifest: Manifest = {
		let mut text = String::new();
		zip.by_name("scene.json").context("this file is not a scene export (scene.json is missing)")?.read_to_string(&mut text)?;
		serde_json::from_str(&text).context("scene.json is not valid")?
	};
	if manifest.app != APP || manifest.format != FORMAT {
		bail!("this scene was exported by an incompatible version");
	}
	if manifest.members.is_empty() || !manifest.members.iter().all(|m| is_member(m)) {
		bail!("scene.json lists no valid pages");
	}
	let wanted = manifest.name.trim().to_owned();
	let base = if is_safe_name(&wanted) { wanted } else { "Imported scene".to_owned() };
	let mut name = base.clone();
	let mut n = 2;
	while scene_exists(config, device, &name) {
		name = format!("{base} {n}");
		n += 1;
	}

	// Everything is checked and read before the first file is written, so a damaged archive leaves nothing behind.
	let mut profiles: Vec<(String, Vec<u8>)> = vec![];
	for member in &manifest.members {
		let mut data = vec![];
		zip.by_name(&format!("members/{member}/profile.json")).with_context(|| format!("the profile of {member} is missing"))?.read_to_end(&mut data)?;
		serde_json::from_slice::<serde_json::Value>(&data).with_context(|| format!("the profile of {member} is not valid"))?;
		profiles.push((member.clone(), data));
	}
	let mut images: Vec<(String, PathBuf, Vec<u8>)> = vec![];
	for i in 0..zip.len() {
		let mut file = zip.by_index(i)?;
		if !file.is_file() {
			continue;
		}
		let Some(path) = file.enclosed_name() else { bail!("the archive contains an unsafe path: {}", file.name()) };
		let path = slash(&path);
		for member in &manifest.members {
			if let Some(relative) = path.strip_prefix(&format!("members/{member}/images/")) {
				let relative = PathBuf::from(relative);
				if relative.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
					bail!("the archive contains an unsafe path: {path}");
				}
				let mut data = vec![];
				file.read_to_end(&mut data)?;
				images.push((member.clone(), relative, data));
				break;
			}
		}
	}

	for (member, data) in profiles {
		let target = profile_file(config, device, &name, &member);
		fs::create_dir_all(target.parent().unwrap())?;
		fs::write(target, data)?;
	}
	for (member, relative, data) in images {
		let target = images_dir(config, device, &name, &member).join(relative);
		fs::create_dir_all(target.parent().unwrap())?;
		fs::write(target, data)?;
	}
	Ok(name)
}

fn config() -> PathBuf {
	crate::shared::config_dir()
}

/// Asks where to save, then exports `scene`. Returns false when the user cancelled.
#[command]
pub async fn export_scene(app: AppHandle, device: String, scene: String) -> Result<bool, Error> {
	// The files on disk must be current: a profile edited a moment ago may still be waiting to be saved.
	let _ = crate::store::profiles::flush_stale_profiles().await;
	let picked = app.dialog().file().set_file_name(format!("{scene}.osdscene")).add_filter("OpenStreamDock scene", &["osdscene"]).blocking_save_file();
	let Some(FilePath::Path(path)) = picked else { return Ok(false) };
	write_scene(&config(), &device, &scene, &path)?;
	Ok(true)
}

/// Asks for a scene file and imports it. Returns the name of the new scene, or nothing when the user cancelled.
#[command]
pub async fn import_scene(app: AppHandle, device: String) -> Result<Option<String>, Error> {
	let picked = app.dialog().file().add_filter("OpenStreamDock scene", &["osdscene"]).blocking_pick_file();
	let Some(FilePath::Path(path)) = picked else { return Ok(None) };
	Ok(Some(read_scene(&config(), &device, &path)?))
}

/// Saves the order of the scenes in the sidebar and in Settings > Scenes (the names of the scenes, first to last).
#[command]
pub fn set_profile_order(device: String, order: Vec<String>) -> Result<(), Error> {
	if device.contains(['/', '\\']) {
		return Err(anyhow::anyhow!("invalid device").into());
	}
	let path = config().join("profiles").join(format!("{device}.order.json"));
	fs::create_dir_all(path.parent().unwrap()).map_err(anyhow::Error::from)?;
	fs::write(path, serde_json::to_string(&order).map_err(anyhow::Error::from)?).map_err(anyhow::Error::from)?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn scratch(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("osd-scenes-{name}-{}", std::process::id()));
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(&dir).unwrap();
		dir
	}

	fn write(path: &Path, text: &str) {
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}

	#[test]
	fn a_scene_with_pages_survives_an_export_and_an_import() {
		let config = scratch("pages");
		let device = "mb-TEST";
		write(&profile_file(&config, device, "Basic é", "Page 1"), r#"{"keys":[1]}"#);
		write(&profile_file(&config, device, "Basic é", "Page 2"), r#"{"keys":[2]}"#);
		write(&images_dir(&config, device, "Basic é", "Page 2").join("Keypad.0.0").join("0.png"), "png-bytes");
		let zip = config.join("out.osdscene");

		write_scene(&config, device, "Basic é", &zip).unwrap();
		let first = read_scene(&config, device, &zip).unwrap();
		let second = read_scene(&config, device, &zip).unwrap();

		assert_eq!(first, "Basic é 2", "the name is taken, so the copy gets a number");
		assert_eq!(second, "Basic é 3");
		assert_eq!(members(&config, device, &first), ["Page 1", "Page 2"]);
		assert_eq!(fs::read_to_string(profile_file(&config, device, &first, "Page 2")).unwrap(), r#"{"keys":[2]}"#);
		assert_eq!(fs::read_to_string(images_dir(&config, device, &first, "Page 2").join("Keypad.0.0").join("0.png")).unwrap(), "png-bytes");
		assert!(members(&config, device, "Basic é").len() == 2, "the original is untouched");
	}

	#[test]
	fn a_scene_without_pages_can_go_to_another_device() {
		let config = scratch("plain");
		write(&profile_file(&config, "mb-A", "Music", PLAIN), r#"{"keys":[]}"#);
		write(&images_dir(&config, "mb-A", "Music", PLAIN).join("Encoder.0.0").join("0.png"), "x");
		let zip = config.join("music.osdscene");
		write_scene(&config, "mb-A", "Music", &zip).unwrap();

		let name = read_scene(&config, "mb-B", &zip).unwrap();
		assert_eq!(name, "Music");
		assert_eq!(members(&config, "mb-B", "Music"), [PLAIN]);
		assert!(images_dir(&config, "mb-B", "Music", PLAIN).join("Encoder.0.0").join("0.png").is_file());
	}

	#[test]
	fn a_file_that_is_not_a_scene_is_refused_and_leaves_nothing() {
		let config = scratch("refuse");
		let junk = config.join("junk.osdscene");
		fs::write(&junk, "not a zip").unwrap();
		assert!(read_scene(&config, "mb-A", &junk).is_err());

		// A zip without scene.json, and one whose manifest names a page that is not in it.
		let other = config.join("other.zip");
		let mut zip = ZipWriter::new(fs::File::create(&other).unwrap());
		zip.start_file("readme.txt", FileOptions::<()>::default()).unwrap();
		zip.write_all(b"hello").unwrap();
		zip.finish().unwrap();
		assert!(read_scene(&config, "mb-A", &other).is_err());

		let broken = config.join("broken.osdscene");
		let mut zip = ZipWriter::new(fs::File::create(&broken).unwrap());
		zip.start_file("scene.json", FileOptions::<()>::default()).unwrap();
		zip.write_all(br#"{"app":"OpenStreamDock","format":1,"name":"Ghost","members":["Page 1"]}"#).unwrap();
		zip.finish().unwrap();
		assert!(read_scene(&config, "mb-A", &broken).is_err());
		assert!(!config.join("profiles").exists(), "a refused import writes nothing");
	}

	#[test]
	fn paths_that_climb_out_of_the_scene_are_refused() {
		let config = scratch("slip");
		let evil = config.join("evil.osdscene");
		let mut zip = ZipWriter::new(fs::File::create(&evil).unwrap());
		let options = FileOptions::<()>::default();
		zip.start_file("scene.json", options).unwrap();
		zip.write_all(br#"{"app":"OpenStreamDock","format":1,"name":"Evil","members":["scene"]}"#).unwrap();
		zip.start_file("members/scene/profile.json", options).unwrap();
		zip.write_all(b"{}").unwrap();
		zip.start_file("members/scene/images/../../../escaped.txt", options).unwrap();
		zip.write_all(b"gotcha").unwrap();
		zip.finish().unwrap();

		assert!(read_scene(&config, "mb-A", &evil).is_err());
		assert!(!config.join("escaped.txt").exists());
		assert!(!config.join("profiles").exists());
	}

	#[test]
	fn names_that_are_not_file_names_are_refused() {
		for bad in ["", "  ", "..", "a/b", "a\\b", "a:b"] {
			assert!(!is_safe_name(bad), "{bad:?}");
		}
		assert!(is_safe_name("Basic é 2"));
	}
}
