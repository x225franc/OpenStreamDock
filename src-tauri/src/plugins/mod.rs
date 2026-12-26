pub mod info_param;
pub mod manifest;
mod webserver;

use crate::APP_HANDLE;
use crate::built_info::TARGET;
use crate::shared::{CATEGORIES, Category, config_dir, convert_icon, is_flatpak, log_dir};

use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::{LazyLock, mpsc};
use std::{fs, path};

use tauri::{AppHandle, Manager};

use futures::StreamExt;
use tokio::net::{TcpListener, TcpStream};

use anyhow::anyhow;
use log::{error, warn};
use tokio::sync::{Mutex, RwLock};

pub enum PluginChildType {
	Wine,
	Native,
	Node,
}

enum PluginInstance {
	Webview,
	Wine(Child),
	Native(Child),
	Node(Child),
}

pub static DEVICE_NAMESPACES: LazyLock<RwLock<HashMap<String, String>>> = LazyLock::new(|| RwLock::new(HashMap::new()));
static INSTANCES: LazyLock<Mutex<HashMap<String, PluginInstance>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// How many liveness requests each webview plugin page has made since it was started.
/// A hidden page that the system froze (typically across a sleep) stops making them.
static HEARTBEATS: LazyLock<std::sync::Mutex<HashMap<String, u64>>> = LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

/// Called by the plugin web server when a plugin page answers a liveness request.
pub fn record_heartbeat(uuid: &str) {
	if let Ok(mut heartbeats) = HEARTBEATS.lock() {
		*heartbeats.entry(uuid.to_owned()).or_insert(0) += 1;
	}
}

fn heartbeat_count(uuid: &str) -> u64 {
	HEARTBEATS.lock().ok().and_then(|heartbeats| heartbeats.get(uuid).copied()).unwrap_or(0)
}

pub static PORT_BASE: LazyLock<u16> = LazyLock::new(|| {
	let mut base = 57116;
	loop {
		let websocket_result = std::net::TcpListener::bind(format!("127.0.0.1:{}", base));
		let webserver_result = std::net::TcpListener::bind(format!("127.0.0.1:{}", base + 2));
		if websocket_result.is_ok() && webserver_result.is_ok() {
			log::debug!("Using ports {} and {}", base, base + 2);
			break;
		}
		base += 1;
	}
	base
});

/// Attach a kernel-enforced "die when parent dies" signal to a plugin child process.
#[cfg(target_os = "linux")]
fn attach_parent_death_signal(command: &mut Command) {
	use std::os::unix::process::CommandExt;
	// SAFETY: `libc::prctl` is async-signal-safe.
	unsafe {
		command.pre_exec(move || {
			if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM as libc::c_ulong) != 0 {
				return Err(std::io::Error::last_os_error());
			}
			Ok(())
		});
	}
}

pub type SpawnRequest = Box<dyn FnOnce() -> Result<(String, PluginChildType, Command), anyhow::Error> + Send>;

/// Initialise a plugin from a given directory.
pub async fn initialise_plugin(path: path::PathBuf, spawner_tx: mpsc::Sender<SpawnRequest>) -> anyhow::Result<()> {
	let plugin_uuid = path.file_name().unwrap().to_str().unwrap().to_owned();
	let plugin_uuid_2 = plugin_uuid.clone();

	let mut manifest = manifest::read_manifest(&path)?;

	if let Some(icon) = manifest.category_icon {
		let category_icon_path = path.join(icon);
		manifest.category_icon = Some(convert_icon(category_icon_path.to_string_lossy().to_string()));
	}

	for action in &mut manifest.actions {
		plugin_uuid.clone_into(&mut action.plugin);

		let action_icon_path = path.join(action.icon.clone());
		action.icon = convert_icon(action_icon_path.to_str().unwrap().to_owned());

		if !action.property_inspector.is_empty() {
			action.property_inspector = path.join(&action.property_inspector).to_string_lossy().to_string();
		} else if let Some(ref property_inspector) = manifest.property_inspector_path {
			action.property_inspector = path.join(property_inspector).to_string_lossy().to_string();
		}

		if let Some(encoder) = &mut action.encoder {
			if !encoder.icon.is_empty() {
				let encoder_icon_path = path.join(encoder.icon.clone());
				encoder.icon = convert_icon(encoder_icon_path.to_str().unwrap().to_owned());
			}

			if !encoder.background.is_empty() {
				let encoder_background_path = path.join(encoder.background.clone());
				encoder.background = convert_icon(encoder_background_path.to_str().unwrap().to_owned());
			}
		}

		for state in &mut action.states {
			if state.image == "actionDefaultImage" {
				state.image.clone_from(&action.icon);
			} else {
				let state_icon = path.join(state.image.clone());
				state.image = convert_icon(state_icon.to_str().unwrap().to_owned());
			}

			if let Some(substitute) = substitute_font(&state.family) {
				substitute.clone_into(&mut state.family);
			}
		}
	}

	{
		let mut categories = CATEGORIES.write().await;
		if let Some(category) = categories.get_mut(&manifest.category) {
			for action in manifest.actions {
				if let Some(index) = category.actions.iter().position(|v| v.uuid == action.uuid) {
					category.actions.remove(index);
				}
				category.actions.push(action);
			}
		} else {
			let mut category: Category = Category {
				icon: manifest.category_icon,
				actions: vec![],
			};
			for action in manifest.actions {
				category.actions.push(action);
			}
			if !category.actions.is_empty() {
				categories.insert(manifest.category, category);
			}
		}
	}

	if let Some(namespace) = manifest.device_namespace {
		DEVICE_NAMESPACES.write().await.insert(namespace, plugin_uuid.to_owned());
	}

	#[cfg(target_os = "windows")]
	let platform = "windows";
	#[cfg(target_os = "macos")]
	let platform = "mac";
	#[cfg(target_os = "linux")]
	let platform = "linux";

	let mut code_path = manifest.code_path;
	let mut use_wine = false;
	let mut supported = false;

	// Determine the method used to run the plugin based on its supported operating systems and the current operating system.
	for os in manifest.os {
		if os.platform == platform {
			#[cfg(target_os = "windows")]
			if manifest.code_path_windows.is_some() {
				code_path = manifest.code_path_windows.clone();
			}
			#[cfg(target_os = "macos")]
			if manifest.code_path_macos.is_some() {
				code_path = manifest.code_path_macos;
			}
			#[cfg(target_os = "linux")]
			if manifest.code_path_linux.is_some() {
				code_path = manifest.code_path_linux;
			}
			code_path = manifest.code_paths.and_then(|p| p.get(TARGET).cloned()).or(code_path);

			use_wine = false;

			supported = true;
			break;
		} else if os.platform == "windows" {
			use_wine = true;
			supported = true;
		}
	}

	if code_path.is_none() && use_wine {
		code_path = manifest.code_path_windows;
	}

	if !supported || code_path.is_none() {
		return Err(anyhow!("unsupported on platform {}", platform));
	}

	let code_path = code_path.unwrap();
	let args = [
		"-port".to_owned(),
		PORT_BASE.to_string(),
		"-pluginUUID".to_owned(),
		plugin_uuid.clone(),
		"-registerEvent".to_owned(),
		"registerPlugin".to_owned(),
		"-info".to_owned(),
	];

	if code_path.to_lowercase().ends_with(".html") || code_path.to_lowercase().ends_with(".htm") || code_path.to_lowercase().ends_with(".xhtml") {
		let url = format!("http://127.0.0.1:{}/", *PORT_BASE + 2) + path.join(code_path).to_str().unwrap();
		let window = tauri::WebviewWindowBuilder::new(APP_HANDLE.get().unwrap(), plugin_uuid.replace('.', "_"), tauri::WebviewUrl::External(url.parse()?))
			.title(manifest.name)
			.additional_browser_args(crate::shared::WEBVIEW_ARGS)
			.visible(false)
			.build()?;

		if fs::exists(path.join("debug")).unwrap_or(false) {
			let _ = window.show();
			window.open_devtools();
		}

		let info = info_param::make_info(plugin_uuid.to_owned(), manifest.version, false).await;
		window.eval(format!(
			r#"const opendeckInit = () => {{
				try {{
					if (document.readyState !== "complete") throw new Error("not ready");
					if (typeof connectOpenActionSocket === "function") connectOpenActionSocket({port}, "{uuid}", "{event}", `{info}`);
					else connectElgatoStreamDeckSocket({port}, "{uuid}", "{event}", `{info}`);
				}} catch (e) {{
					setTimeout(opendeckInit, 10);
				}}
			}};
			opendeckInit();
			"#,
			port = *PORT_BASE,
			uuid = plugin_uuid,
			event = "registerPlugin",
			info = serde_json::to_string(&info)?
		))?;

		if let Ok(mut heartbeats) = HEARTBEATS.lock() {
			heartbeats.remove(&plugin_uuid);
		}
		INSTANCES.lock().await.insert(plugin_uuid, PluginInstance::Webview);
	} else if code_path.to_lowercase().ends_with(".js") || code_path.to_lowercase().ends_with(".mjs") || code_path.to_lowercase().ends_with(".cjs") {
		// Check for Node.js installation and version in one go.
		let command = if is_flatpak() { "flatpak-spawn" } else { "node" };
		let extra_args = if is_flatpak() { vec!["--host", "node"] } else { vec![] };
		let mut version_command = Command::new(command);
		version_command.args(&extra_args).arg("--version");
		#[cfg(target_os = "windows")]
		{
			// A release build has no console, so without this flag each check flashes a console window.
			use std::os::windows::process::CommandExt;
			version_command.creation_flags(0x08000000);
		}
		let version_output = version_command.output();
		if version_output.is_err() || String::from_utf8(version_output.unwrap().stdout).unwrap().trim() < "v20.0.0" {
			return Err(anyhow!("Node.js version 20.0.0 or higher is required"));
		}

		let info = info_param::make_info(plugin_uuid.to_owned(), manifest.version, true).await;
		let log_file = fs::File::create(log_dir().join("plugins").join(format!("{plugin_uuid}.log")))?;

		spawner_tx
			.send(Box::new(move || {
				let mut command = Command::new(command);
				command
					.current_dir(path)
					.args(extra_args)
					.arg(code_path)
					.args(args)
					.arg(serde_json::to_string(&info)?)
					.stdout(Stdio::from(log_file.try_clone()?))
					.stderr(Stdio::from(log_file));
				#[cfg(target_os = "linux")]
				attach_parent_death_signal(&mut command);
				#[cfg(target_os = "windows")]
				{
					use std::os::windows::process::CommandExt;
					command.creation_flags(0x08000000);
				}
				Ok((plugin_uuid, PluginChildType::Node, command))
			}))
			.map_err(|e| anyhow!(e.to_string()))?;
	} else if use_wine {
		let command = if is_flatpak() { "flatpak-spawn" } else { "wine" };
		let extra_args = if is_flatpak() { vec!["--host", "wine"] } else { vec![] };
		let result = Command::new(command)
			.args(&extra_args)
			.arg("--version")
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.and_then(|mut child| child.wait())
			.map(|status| status.success());
		if !matches!(result, Ok(true)) {
			return Err(anyhow!("failed to detect an installation of Wine"));
		}

		let info = info_param::make_info(plugin_uuid.to_owned(), manifest.version, true).await;
		let log_file = fs::File::create(log_dir().join("plugins").join(format!("{plugin_uuid}.log")))?;

		spawner_tx
			.send(Box::new(move || {
				let mut command = Command::new(command);
				command
					.current_dir(&path)
					.args(extra_args)
					.arg(code_path)
					.args(args)
					.arg(serde_json::to_string(&info)?)
					.stdout(Stdio::from(log_file.try_clone()?))
					.stderr(Stdio::from(log_file));
				if crate::store::get_settings().value.separatewine {
					command.env("WINEPREFIX", path.join("wineprefix").to_string_lossy().to_string());
				} else {
					let _ = fs::remove_dir_all(path.join("wineprefix"));
				}
				#[cfg(target_os = "linux")]
				attach_parent_death_signal(&mut command);
				Ok((plugin_uuid, PluginChildType::Wine, command))
			}))
			.map_err(|e| anyhow!(e.to_string()))?;
	} else {
		let info = info_param::make_info(plugin_uuid.to_owned(), manifest.version, false).await;
		let log_file = fs::File::create(log_dir().join("plugins").join(format!("{plugin_uuid}.log")))?;

		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			let executable_path = path.join(&code_path);
			let permissions = fs::metadata(&executable_path)?.permissions();
			if permissions.mode() & 0o111 == 0 {
				fs::set_permissions(executable_path, fs::Permissions::from_mode(0o755))?;
			}
		}

		spawner_tx
			.send(Box::new(move || {
				let mut command = Command::new(path.join(code_path));
				command
					.current_dir(path)
					.args(args)
					.arg(serde_json::to_string(&info)?)
					.stdout(Stdio::from(log_file.try_clone()?))
					.stderr(Stdio::from(log_file));
				#[cfg(target_os = "linux")]
				attach_parent_death_signal(&mut command);
				#[cfg(target_os = "windows")]
				{
					use std::os::windows::process::CommandExt;
					command.creation_flags(0x08000000);
				}
				Ok((plugin_uuid, PluginChildType::Native, command))
			}))
			.map_err(|e| anyhow!(e.to_string()))?;
	}

	if let Some(applications) = manifest.applications_to_monitor
		&& let Some(applications) = applications.get(platform)
	{
		crate::application_watcher::start_monitoring(&plugin_uuid_2, applications).await;
	}

	Ok(())
}

pub async fn deactivate_plugin(app: &AppHandle, uuid: &str) -> Result<(), anyhow::Error> {
	{
		let mut namespaces = DEVICE_NAMESPACES.write().await;
		if let Some((namespace, _)) = namespaces.clone().iter().find(|(_, plugin)| uuid == **plugin) {
			namespaces.remove(namespace);
			drop(namespaces);
			let devices = crate::shared::DEVICES.iter().map(|v| v.key().to_owned()).filter(|id| &id[..2] == namespace).collect::<Vec<_>>();
			for device in devices {
				crate::events::inbound::devices::deregister_device("", crate::events::inbound::PayloadEvent { payload: device }).await?;
			}
			crate::events::frontend::update_devices().await;
		}
	}

	crate::application_watcher::stop_monitoring(uuid).await;

	if let Some(instance) = INSTANCES.lock().await.remove(uuid) {
		match instance {
			PluginInstance::Webview => {
				let label = uuid.replace('.', "_");
				if let Some(window) = app.get_webview_window(&label) {
					window.close()?;
					// Closing is asynchronous and a window with the same label cannot be created while the old one exists:
					// wait until it is really gone, or the replacement started right after would fail.
					for attempt in 0..100 {
						if app.get_webview_window(&label).is_none() {
							break;
						}
						if attempt == 40 {
							let _ = window.destroy();
						}
						tokio::time::sleep(std::time::Duration::from_millis(50)).await;
					}
				}
			}
			PluginInstance::Node(mut child) | PluginInstance::Wine(mut child) | PluginInstance::Native(mut child) => {
				child.kill()?;
				child.wait()?;
			}
		}
		crate::events::forget_plugin_socket(uuid).await;
		Ok(())
	} else {
		Err(anyhow!("instance of plugin {} not found", uuid))
	}
}

#[cfg(windows)]
pub async fn deactivate_plugins() {
	let uuids = {
		let instances = INSTANCES.lock().await;
		instances.keys().cloned().collect::<Vec<_>>()
	};

	let app = APP_HANDLE.get().unwrap();
	for uuid in uuids {
		let _ = deactivate_plugin(app, &uuid).await;
	}
}

/// Resolve an entry of the plugins directory to the plugin folder it refers to, following a symlink relative to the plugins directory.
/// Returns `Ok(None)` if the entry is not a directory, and an error if it or its symlink target cannot be read.
pub fn resolve_plugin_entry(entry: &path::Path) -> std::io::Result<Option<path::PathBuf>> {
	let path = if fs::symlink_metadata(entry)?.is_symlink() {
		entry.parent().unwrap_or_else(|| path::Path::new(".")).join(fs::read_link(entry)?)
	} else {
		entry.to_owned()
	};
	Ok(fs::metadata(&path)?.is_dir().then_some(path))
}

/// Initialise plugins from the plugins directory.
pub fn initialise_plugins() {
	tokio::spawn(init_websocket_server());
	tokio::spawn(webserver::init_webserver(config_dir()));
	tokio::spawn(watch_webview_plugins());

	let plugin_dir = config_dir().join("plugins");
	let _ = fs::create_dir_all(&plugin_dir);
	let _ = fs::create_dir_all(log_dir().join("plugins"));

	if let Ok(Ok(entries)) = APP_HANDLE.get().unwrap().path().resolve("plugins", tauri::path::BaseDirectory::Resource).map(fs::read_dir) {
		for entry in entries.flatten() {
			if let Err(error) = (|| -> Result<(), anyhow::Error> {
				let builtin_version = semver::Version::parse(&serde_json::from_slice::<manifest::PluginManifest>(&fs::read(entry.path().join("manifest.json"))?)?.version)?;
				let existing_path = plugin_dir.join(entry.file_name());
				if (|| -> Result<(), anyhow::Error> {
					let existing_version = semver::Version::parse(&serde_json::from_slice::<manifest::PluginManifest>(&fs::read(existing_path.join("manifest.json"))?)?.version)?;
					if existing_version < builtin_version {
						Err(anyhow::anyhow!("builtin version is newer than existing version"))
					} else {
						Ok(())
					}
				})()
				.is_err()
				{
					if existing_path.exists() {
						fs::rename(&existing_path, existing_path.with_extension("old"))?;
					}
					if crate::shared::copy_dir(entry.path(), &existing_path).is_err() && existing_path.with_extension("old").exists() {
						fs::rename(existing_path.with_extension("old"), &existing_path)?;
					}
					let _ = fs::remove_dir_all(existing_path.with_extension("old"));
				}
				Ok(())
			})() {
				error!("Failed to upgrade builtin plugin {}: {}", entry.file_name().to_string_lossy(), error);
			}
		}
	}

	let (tx, rx) = mpsc::channel::<SpawnRequest>();
	APP_HANDLE.get().unwrap().manage(tx.clone());

	// Use a dedicated spawner thread so that plugin processes don't die due to PR_SET_PDEATHSIG when the parent Tokio worker exits
	std::thread::spawn(|| {
		for f in rx {
			match f() {
				Ok((plugin_uuid, child_type, mut command)) => match command.spawn() {
					Ok(child) => {
						INSTANCES.blocking_lock().insert(
							plugin_uuid,
							match child_type {
								PluginChildType::Wine => PluginInstance::Wine(child),
								PluginChildType::Native => PluginInstance::Native(child),
								PluginChildType::Node => PluginInstance::Node(child),
							},
						);
					}
					Err(error) => warn!("Failed to initialise plugin {}: {}", plugin_uuid, error),
				},
				Err(error) => warn!("Failed to initialise plugin: {}", error),
			}
		}
	});

	// Iterate through all directory entries in the plugins folder and initialise them as plugins if appropriate
	match fs::read_dir(&plugin_dir) {
		Ok(entries) => {
			for entry in entries {
				match entry.map(|entry| resolve_plugin_entry(&entry.path())) {
					Ok(Ok(Some(path))) => {
						let spawner_tx = tx.clone();
						tokio::spawn(async move {
							if let Err(error) = initialise_plugin(path.clone(), spawner_tx).await {
								warn!("Failed to initialise plugin at {}: {:#}", path.display(), error);
							}
						});
					}
					Ok(Ok(None)) => {}
					Ok(Err(error)) | Err(error) => warn!("Failed to read entry of plugins directory: {}", error),
				}
			}
		}
		Err(error) => error!("Failed to read plugins directory at {}: {}", plugin_dir.display(), error),
	}

	// On macOS, hidden WKWebView windows suspend JavaScript after ~7s.
	// Periodically eval a no-op to keep them alive.
	#[cfg(target_os = "macos")]
	tokio::spawn(async {
		use tauri::Manager;
		let app = APP_HANDLE.get().unwrap();
		loop {
			tokio::time::sleep(std::time::Duration::from_secs(3)).await;
			let instances = INSTANCES.lock().await;
			for (uuid, _) in instances.iter().filter(|(_, instance)| matches!(instance, PluginInstance::Webview)) {
				if let Some(window) = app.get_webview_window(&uuid.replace('.', "_")) {
					let _ = window.eval("void(0);");
				}
			}
		}
	});
}

async fn webview_plugin_uuids() -> Vec<String> {
	INSTANCES.lock().await.iter().filter(|(_, instance)| matches!(instance, PluginInstance::Webview)).map(|(uuid, _)| uuid.to_owned()).collect()
}

/// Ask every webview plugin page to make one request to the plugin web server.
fn send_heartbeats(uuids: &[String]) {
	let Some(app) = APP_HANDLE.get() else { return };
	for uuid in uuids {
		if let Some(window) = app.get_webview_window(&uuid.replace('.', "_")) {
			let _ = window.eval(format!(r#"fetch("/__opendeck_alive/{uuid}", {{ cache: "no-store", mode: "no-cors" }}).catch(() => {{}});"#));
		}
	}
}

/// Webview plugins that were stopped to be restarted and could not be started again yet.
static PENDING_RESTARTS: LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = LazyLock::new(|| std::sync::Mutex::new(std::collections::HashSet::new()));

async fn restart_webview_plugin(uuid: &str, reason: &str) {
	warn!("Webview plugin {uuid} {reason}; restarting it");
	let Some(app) = APP_HANDLE.get() else { return };
	crate::events::frontend::plugins::reload_plugin(app.clone(), uuid.to_owned()).await;
	let running = webview_plugin_uuids().await.iter().any(|running| running == uuid);
	if let Ok(mut pending) = PENDING_RESTARTS.lock() {
		if running {
			pending.remove(uuid);
		} else {
			error!("Webview plugin {uuid} could not be started again; will retry");
			pending.insert(uuid.to_owned());
		}
	}
}

/// Plugins that run in a hidden web page stop running when the system freezes the page (this happens across a
/// sleep) or when their WebSocket is lost, and nothing brings them back: their keys then keep their last image.
/// Restart such a plugin once it stops answering, or once it is no longer registered.
async fn watch_webview_plugins() {
	#[derive(Default)]
	struct Watch {
		last_count: u64,
		missed: u32,
		was_registered: bool,
		unregistered: u32,
	}
	let mut watches: HashMap<String, Watch> = HashMap::new();
	loop {
		tokio::time::sleep(std::time::Duration::from_secs(15)).await;
		let pending: Vec<String> = PENDING_RESTARTS.lock().map(|pending| pending.iter().cloned().collect()).unwrap_or_default();
		for uuid in pending {
			restart_webview_plugin(&uuid, "failed to restart earlier").await;
		}
		let uuids = webview_plugin_uuids().await;
		watches.retain(|uuid, _| uuids.contains(uuid));
		let registered = crate::events::registered_plugins().await;
		for uuid in &uuids {
			let watch = watches.entry(uuid.to_owned()).or_default();
			let count = heartbeat_count(uuid);
			if count > watch.last_count {
				watch.missed = 0;
			} else if count > 0 {
				// It has answered before and no longer does.
				watch.missed += 1;
			}
			watch.last_count = count;
			if registered.contains(uuid) {
				watch.was_registered = true;
				watch.unregistered = 0;
			} else if watch.was_registered {
				watch.unregistered += 1;
			}
			let reason = if watch.missed >= 3 {
				Some("stopped responding")
			} else if watch.unregistered >= 2 {
				Some("lost its connection")
			} else {
				None
			};
			if let Some(reason) = reason {
				watches.remove(uuid);
				restart_webview_plugin(uuid, reason).await;
			}
		}
		send_heartbeats(&uuids);
	}
}

/// After the system wakes up, restart the webview plugins whose page did not survive the sleep.
pub async fn verify_webview_plugins_after_resume() {
	// The pages need a moment to wake up: judging them too early would restart healthy ones.
	tokio::time::sleep(std::time::Duration::from_secs(15)).await;
	let uuids = webview_plugin_uuids().await;
	let before: HashMap<String, u64> = uuids.iter().map(|uuid| (uuid.to_owned(), heartbeat_count(uuid))).collect();
	send_heartbeats(&uuids);
	tokio::time::sleep(std::time::Duration::from_secs(10)).await;
	for uuid in &uuids {
		let count = before[uuid];
		if count > 0 && heartbeat_count(uuid) == count {
			restart_webview_plugin(uuid, "did not survive the sleep").await;
		}
	}
}

/// Start the WebSocket server that plugins communicate with.
async fn init_websocket_server() {
	let listener = match TcpListener::bind(format!("127.0.0.1:{}", *PORT_BASE)).await {
		Ok(listener) => listener,
		Err(error) => {
			error!("Failed to bind plugin WebSocket server to socket: {}", error);
			return;
		}
	};

	#[cfg(windows)]
	{
		use std::os::windows::io::AsRawSocket;
		use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

		unsafe { SetHandleInformation(listener.as_raw_socket() as _, HANDLE_FLAG_INHERIT, 0) };
	}

	while let Ok((stream, _)) = listener.accept().await {
		tokio::spawn(accept_connection(stream));
	}
}

/// Handle incoming data from a WebSocket connection.
async fn accept_connection(stream: TcpStream) {
	// Give up on clients that connect but never finish the handshake or never send a first message.
	const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

	let mut socket = match tokio::time::timeout(TIMEOUT, tokio_tungstenite::accept_async(stream)).await {
		Ok(Ok(socket)) => socket,
		Ok(Err(error)) => {
			warn!("Failed to complete WebSocket handshake: {}", error);
			return;
		}
		Err(_) => {
			warn!("Timed out waiting for WebSocket handshake");
			return;
		}
	};

	// Some Stream Dock plugins (Switch audio devices) send a log message before they register, so keep reading
	// until the registration arrives. Clients that only send a single event and leave end the loop by closing.
	for _ in 0..16 {
		let Ok(Some(Ok(message))) = tokio::time::timeout(TIMEOUT, socket.next()).await else {
			return;
		};
		let Ok(text) = message.clone().into_text() else {
			return;
		};
		match serde_json::from_str(&text) {
			Ok(event) => return crate::events::register_plugin(event, socket).await,
			Err(_) => {
				let _ = crate::events::inbound::process_incoming_message(Ok(message), "", false).await;
			}
		}
	}
}

/// Open-source stand-ins for common Windows/macOS fonts. Windows already ships the originals, so they are kept as-is there.
fn substitute_font(family: &str) -> Option<&'static str> {
	if cfg!(windows) {
		return None;
	}
	match family.to_lowercase().trim() {
		"arial" => Some("Liberation Sans"),
		"arial black" => Some("Archivo Black"),
		"comic sans ms" => Some("Comic Neue"),
		"courier" | "courier new" => Some("Courier Prime"),
		"georgia" => Some("Tinos"),
		"impact" => Some("Anton"),
		"microsoft sans serif" | "times new roman" => Some("Liberation Serif"),
		"tahoma" | "verdana" => Some("Open Sans"),
		"trebuchet ms" => Some("Fira Sans"),
		_ => None,
	}
}
