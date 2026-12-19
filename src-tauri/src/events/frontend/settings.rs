use super::Error;

use crate::built_info;
use crate::shared::{PRODUCT_NAME, config_dir};

use std::fs::{File, read_dir};
use std::io::Write;
use std::path::{Path, PathBuf};

use path_slash::PathExt;
use tauri::{AppHandle, Manager, command};
#[cfg(not(debug_assertions))]
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::{DialogExt, FilePath};
use zip::{ZipWriter, write::FileOptions};

#[command]
pub async fn get_settings() -> crate::store::Settings {
	crate::store::get_settings().value
}

#[command]
pub async fn set_settings(app: AppHandle, settings: crate::store::Settings) -> Result<(), Error> {
	#[cfg(not(debug_assertions))]
	let _ = match settings.autolaunch {
		true => app.autolaunch().enable(),
		false => app.autolaunch().disable(),
	};

	if let Some(window) = app.get_webview_window("main") {
		let _ = window.set_always_on_top(settings.always_on_top);
	}
	crate::mirabox::KNOB_BOOST.store(settings.knob_boost, std::sync::atomic::Ordering::Relaxed);
	crate::events::outbound::devices::set_brightness(settings.brightness).await?;
	crate::device_sleep::update_sleep_timeout_minutes(settings.sleep_timeout_minutes).await?;
	crate::device_sleep::update_sleep_when_computer_locked(settings.sleep_when_computer_locked).await?;

	let mut store = crate::store::SETTINGS_MUT.lock().await;
	store.value = settings;
	store.save()?;
	Ok(())
}

#[command]
pub async fn reset_devices(id: Option<String>) -> Result<(), Error> {
	match id {
		Some(id) => {
			if crate::mirabox::owns(&id) {
				crate::mirabox::clear_screen(&id).await?;
			}
		}
		None => crate::mirabox::reset_devices().await,
	}
	crate::events::frontend::profiles::rerender_images(crate::APP_HANDLE.get().unwrap()).await?;
	Ok(())
}

/// Name of the scratch profile a device is switched to while its other profiles are deleted.
const FACTORY_SCRATCH: &str = "__factory_reset__";

/// Factory reset: deletes every profile and image of every device, leaves each connected device on a single empty "Default"
/// profile, and puts every setting back to its default.
#[command]
pub async fn factory_reset(app: AppHandle) -> Result<(), Error> {
	let devices: Vec<String> = crate::shared::DEVICES.iter().map(|entry| entry.id.clone()).collect();

	for device in &devices {
		// Switching to a scratch profile first makes the plugins see the current profile disappear.
		super::profiles::set_selected_profile(device.clone(), FACTORY_SCRATCH.to_owned()).await?;
		for profile in crate::store::profiles::get_device_profiles(device)? {
			if profile != FACTORY_SCRATCH {
				super::profiles::delete_profile(device.clone(), profile).await;
			}
		}
		super::profiles::rename_profile(device.clone(), FACTORY_SCRATCH.to_owned(), "Default".to_owned(), false).await?;
	}

	// Backups, leftovers of renamed profiles and devices that are not connected right now.
	let profiles_dir = config_dir().join("profiles");
	if let Ok(entries) = read_dir(&profiles_dir) {
		for entry in entries.flatten() {
			let path = entry.path();
			let name = entry.file_name().to_string_lossy().into_owned();
			if path.is_dir() {
				if devices.contains(&name) {
					if let Ok(inner) = read_dir(&path) {
						for item in inner.flatten() {
							if item.file_name() == "Default.json" {
								continue;
							}
							let _ = if item.path().is_dir() { std::fs::remove_dir_all(item.path()) } else { std::fs::remove_file(item.path()) };
						}
					}
				} else {
					let _ = std::fs::remove_dir_all(&path);
				}
			} else if let Some(device) = name.strip_suffix(".json").or_else(|| name.strip_suffix(".json.bak")).or_else(|| name.strip_suffix(".json.temp"))
				&& !devices.iter().any(|d| d == device)
			{
				// The remembered selection of a device that is not connected.
				let _ = std::fs::remove_file(&path);
			}
		}
	}
	let images_dir = config_dir().join("images");
	let _ = std::fs::remove_dir_all(&images_dir);
	let _ = std::fs::create_dir_all(&images_dir);

	let defaults = crate::store::Settings::default();
	if let Some(window) = app.get_webview_window("main") {
		let _ = window.set_always_on_top(defaults.always_on_top);
	}
	crate::events::outbound::devices::set_brightness(defaults.brightness).await?;
	{
		let mut store = crate::store::SETTINGS_MUT.lock().await;
		store.value = defaults;
		store.save()?;
	}

	crate::events::frontend::profiles::rerender_images(&app).await?;
	Ok(())
}

#[command]
pub fn open_config_directory() -> Result<(), Error> {
	if let Err(error) = open::that_detached(config_dir()) {
		return Err(anyhow::Error::from(error).into());
	}
	Ok(())
}

#[command]
pub fn open_log_directory() -> Result<(), Error> {
	if let Err(error) = open::that_detached(crate::shared::log_dir()) {
		return Err(anyhow::Error::from(error).into());
	}
	Ok(())
}

#[command]
pub fn get_build_info() -> String {
	format!(
		r#"
		<details>
			<summary> {} v{} ({}) on {} </summary>
			{}
		</details>
		"#,
		PRODUCT_NAME,
		built_info::PKG_VERSION,
		built_info::GIT_COMMIT_HASH_SHORT.unwrap_or("commit hash unknown"),
		built_info::TARGET,
		built_info::DIRECT_DEPENDENCIES_STR
	)
}

/// A backup made by this application has the settings and/or the profiles at its root.
fn looks_like_backup(dir: &Path) -> bool {
	dir.join("settings.json").is_file() || dir.join("profiles").is_dir()
}

fn add_dir_to_zip<W: Write + std::io::Seek>(zip: &mut ZipWriter<W>, base_dir: &Path, current_dir: &Path, options: FileOptions<()>, skip_paths: &[PathBuf]) -> std::io::Result<()> {
	for entry in read_dir(current_dir)? {
		let entry = entry?;
		let path = entry.path();
		if skip_paths.contains(&path) {
			continue;
		}
		let relative = path.strip_prefix(base_dir).unwrap();

		if path.is_dir() {
			zip.add_directory(relative.to_slash_lossy(), options)?;
			add_dir_to_zip(zip, base_dir, &path, options, skip_paths)?;
		} else {
			// A file another program keeps locked (a log, a database) must not make the whole backup fail.
			let mut file = match File::open(&path) {
				Ok(file) => file,
				Err(error) => {
					log::warn!("Backup: skipping {}: {error}", path.display());
					continue;
				}
			};
			zip.start_file(relative.to_slash_lossy(), options)?;
			std::io::copy(&mut file, zip)?;
		}
	}
	Ok(())
}

#[command]
pub async fn backup_config_directory(app: AppHandle) -> Result<bool, Error> {
	let filename = format!(
		"{}_config_{}_{}_{}.zip",
		PRODUCT_NAME,
		std::env::consts::OS,
		std::env::consts::ARCH.replace("_", "-"),
		chrono::Local::now().format("%Y%m%d")
	);

	let path = app
		.dialog()
		.file()
		.set_file_name(filename)
		.add_filter(format!("{} config backup", PRODUCT_NAME), &["zip"])
		.blocking_save_file();

	let Some(FilePath::Path(path)) = path else {
		return Ok(false);
	};
	let _ = std::fs::remove_file(&path);

	let temp_path = path.with_extension("zip.part");
	let file = File::create(&temp_path)?;

	let mut skip_paths = vec![temp_path.clone()];
	let config_dir = config_dir();

	if let Some(builtin_plugins) = app
		.path()
		.resolve("plugins", tauri::path::BaseDirectory::Resource)
		.ok()
		.and_then(|p| read_dir(p).ok())
		.map(|e| e.into_iter().flatten().map(|x| config_dir.join("plugins").join(x.file_name())).collect::<Vec<_>>())
	{
		skip_paths.extend(builtin_plugins);
	};

	let mut zip = ZipWriter::new(file);
	let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
	add_dir_to_zip(&mut zip, &config_dir, &config_dir, options, &skip_paths)?;
	zip.finish().map_err(anyhow::Error::from)?;

	std::fs::rename(temp_path, path)?;

	Ok(true)
}

#[command]
pub async fn restore_config_directory(app: AppHandle) -> Result<(), Error> {
	let path = app.dialog().file().add_filter(format!("{} config backup", PRODUCT_NAME), &["zip"]).blocking_pick_file();

	let Some(FilePath::Path(path)) = path else {
		return Ok(());
	};

	let config_dir = config_dir();
	let temp_dir = config_dir.with_extension("temp");
	let backup_dir = config_dir.with_extension("bak");
	let _ = std::fs::remove_dir_all(&temp_dir);
	let _ = std::fs::remove_dir_all(&backup_dir);

	if let Err(error) = crate::zip_extract::extract(File::open(path)?, &temp_dir, None) {
		let _ = std::fs::remove_dir_all(&temp_dir);
		return Err(anyhow::anyhow!("this file is not a valid backup: {error}").into());
	}
	// A zip that is not a backup of this application must not replace the configuration.
	if !looks_like_backup(&temp_dir) {
		let _ = std::fs::remove_dir_all(&temp_dir);
		return Err(anyhow::anyhow!("this file is not an {PRODUCT_NAME} backup (no settings or profiles in it)").into());
	}
	#[cfg(windows)]
	crate::plugins::deactivate_plugins().await;
	if let Err(error) = std::fs::rename(&config_dir, &backup_dir) {
		// Something still holds a file open: the configuration has not changed, but the plugins were stopped, so start over.
		log::error!("Restore: could not move the current configuration away: {error}");
		let _ = std::fs::remove_dir_all(&temp_dir);
		crate::shared::restart(&app);
	}
	if let Err(error) = std::fs::rename(&temp_dir, &config_dir) {
		log::error!("Restore: could not put the backup in place, going back to the previous configuration: {error}");
		let _ = std::fs::rename(&backup_dir, &config_dir);
		crate::shared::restart(&app);
	}
	let _ = std::fs::remove_dir_all(backup_dir);

	crate::shared::restart(&app);
}

#[command]
pub async fn set_boot_logo(id: String, image: String) -> Result<(), Error> {
	if !crate::mirabox::owns(&id) {
		return Err(anyhow::anyhow!("this device does not support a custom boot logo").into());
	}
	crate::mirabox::set_boot_logo(&id, &image).await?;
	Ok(())
}

#[command]
pub async fn key_image_test(id: String) -> Result<(), Error> {
	if !crate::mirabox::owns(&id) {
		return Err(anyhow::anyhow!("not a Mirabox device").into());
	}
	crate::mirabox::key_image_test(&id).await?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
		fn walk(base: &Path, current: &Path, out: &mut Vec<(String, Vec<u8>)>) {
			for entry in read_dir(current).unwrap().flatten() {
				let path = entry.path();
				if path.is_dir() {
					walk(base, &path, out);
				} else {
					out.push((path.strip_prefix(base).unwrap().to_slash_lossy().into_owned(), std::fs::read(&path).unwrap()));
				}
			}
		}
		let mut out = vec![];
		walk(dir, dir, &mut out);
		out.sort();
		out
	}

	fn scratch(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("osd-backup-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		dir
	}

	#[test]
	fn a_backup_restores_to_the_same_files() {
		let root = scratch("roundtrip");
		let config = root.join("config");
		for (path, text) in [
			("settings.json", r#"{"language":"fr"}"#),
			("profiles/mb-A/Basic/Page 1.json", "{}"),
			("profiles/mb-A/Basic é/Page 2.json", "{\"a\":1}"),
			("images/mb-A/Basic/Keypad.0.0/0.png", "png"),
			("plugins/x.sdPlugin/manifest.json", "{}"),
		] {
			let file = config.join(path);
			std::fs::create_dir_all(file.parent().unwrap()).unwrap();
			std::fs::write(file, text).unwrap();
		}
		std::fs::create_dir_all(config.join("logs")).unwrap();

		let zip_path = root.join("backup.zip");
		let mut zip = ZipWriter::new(File::create(&zip_path).unwrap());
		let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
		add_dir_to_zip(&mut zip, &config, &config, options, &[]).unwrap();
		zip.finish().unwrap();

		let restored = root.join("restored");
		crate::zip_extract::extract(File::open(&zip_path).unwrap(), &restored, None).unwrap();
		assert_eq!(tree(&config), tree(&restored));
		assert!(looks_like_backup(&restored));
	}

	#[test]
	fn something_that_is_not_a_backup_is_recognised() {
		let dir = scratch("notbackup");
		std::fs::write(dir.join("readme.txt"), "x").unwrap();
		assert!(!looks_like_backup(&dir));
		std::fs::create_dir_all(dir.join("profiles")).unwrap();
		assert!(looks_like_backup(&dir));
	}

	#[test]
	fn a_file_that_cannot_be_opened_is_skipped_not_fatal() {
		let root = scratch("skip");
		let config = root.join("config");
		std::fs::create_dir_all(&config).unwrap();
		std::fs::write(config.join("settings.json"), "{}").unwrap();
		std::fs::write(config.join("applications.json"), "[]").unwrap();
		// A skipped path stands in for a locked file: the backup carries on without it.
		std::fs::write(config.join("locked.log"), "x").unwrap();
		let mut zip = ZipWriter::new(File::create(root.join("b.zip")).unwrap());
		let options = FileOptions::default();
		add_dir_to_zip(&mut zip, &config, &config, options, &[config.join("locked.log")]).unwrap();
		zip.finish().unwrap();
		let restored = root.join("restored");
		crate::zip_extract::extract(File::open(root.join("b.zip")).unwrap(), &restored, None).unwrap();
		assert_eq!(tree(&restored).len(), 2, "settings and applications, without the skipped file");
	}
}
