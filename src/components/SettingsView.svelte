<script lang="ts">
	import ClockClockwise from "phosphor-svelte/lib/ClockClockwise";
	import ClockCounterClockwise from "phosphor-svelte/lib/ClockCounterClockwise";
	import Gear from "phosphor-svelte/lib/Gear";
	import Heart from "phosphor-svelte/lib/Heart";
	import Scroll from "phosphor-svelte/lib/Scroll";
	import Star from "phosphor-svelte/lib/Star";
	import Popup from "./Popup.svelte";
	import Tooltip from "./Tooltip.svelte";

	import { t } from "$lib/i18n";
	import { settings } from "$lib/settings";
	import { PRODUCT_NAME } from "$lib/singletons";

	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";
	import { message } from "@tauri-apps/plugin-dialog";

	import type { DeviceInfo } from "$lib/DeviceInfo";
	import { onMount } from "svelte";

	let tab: "general" | "device" | "scenes" | "style" | "advanced" = "general";
	let devices: { [id: string]: DeviceInfo } = {};
	let deviceId = "";
	let profiles: string[] = [];
	let selectedScene = "";
	async function loadDevices() {
		devices = await invoke("get_devices");
		if (!devices[deviceId]) deviceId = Object.keys(devices)[0] ?? "";
		await loadScenes();
	}
	async function loadScenes() {
		profiles = deviceId ? await invoke("get_profiles", { device: deviceId }) : [];
		if (!profiles.includes(selectedScene)) selectedScene = "";
	}
	$: if (showPopup) loadDevices();
	let logoInput: HTMLInputElement;
	let logoBusy = false;
	let logoMessage = "";
	let logoError = false;
	async function chooseLogo() {
		const file = logoInput.files?.[0];
		logoInput.value = "";
		if (!file) return;
		logoBusy = true;
		logoMessage = "";
		try {
			const image = await new Promise<string>((resolve, reject) => {
				const reader = new FileReader();
				reader.onload = () => resolve(reader.result as string);
				reader.onerror = () => reject(reader.error);
				reader.readAsDataURL(file);
			});
			await invoke("set_boot_logo", { id: deviceId, image });
			logoError = false;
			logoMessage = "Boot logo sent. Power-cycle the device to see it.";
		} catch (error) {
			logoError = true;
			logoMessage = `Failed: ${error}`;
		} finally {
			logoBusy = false;
		}
	}

	$: serial = deviceId.startsWith("mb-") ? deviceId.slice(3) : deviceId;
	async function addScene() {
		let n = 1;
		while (profiles.includes(`Scene ${n}`)) n++;
		await invoke("set_selected_profile", { device: deviceId, id: `Scene ${n}` });
		await loadScenes();
	}
	async function removeScene() {
		if (!selectedScene || profiles.length < 2) return;
		await invoke("delete_profile", { device: deviceId, profile: selectedScene });
		await loadScenes();
	}
	async function renameScene() {
		if (!selectedScene) return;
		const name = prompt("Scene name", selectedScene)?.trim();
		if (!name || name == selectedScene || profiles.includes(name)) return;
		await invoke("rename_profile", { device: deviceId, oldId: selectedScene, newId: name, retain: false });
		selectedScene = name;
		await loadScenes();
	}
	async function duplicateScene() {
		if (!selectedScene) return;
		let n = 2;
		while (profiles.includes(`${selectedScene} ${n}`)) n++;
		await invoke("rename_profile", { device: deviceId, oldId: selectedScene, newId: `${selectedScene} ${n}`, retain: true });
		await loadScenes();
	}
	async function resetDevice(all: boolean) {
		await invoke("reset_devices", { id: all ? null : deviceId });
	}
	function setStyle(key: string, toggle: boolean | string) {
		if (!$settings) return;
		const cur = $settings as any;
		cur[key] = toggle === true ? !cur[key] : toggle === false ? !cur[key] : toggle;
		$settings = cur;
	}
	function restoreStyle() {
		if (!$settings) return;
		Object.assign($settings, { title_hidden: false, title_position: "bottom", title_font: "Segoe UI", title_size: 10, title_bold: false, title_italic: false, title_underline: false, title_color: "#ffffff" });
		$settings = $settings;
	}

	let showPopup: boolean;
	let buildInfo: string;
	(async () => (buildInfo = await invoke("get_build_info")))();

	listen("device_brightness", ({ payload }: { payload: { action: string; value: number } }) => {
		if (!$settings) return;
		let value = $settings.brightness;
		switch (payload.action) {
			case "increase":
				value += payload.value;
				break;
			case "decrease":
				value -= payload.value;
				break;
			default:
				value = payload.value;
				break;
		}
		$settings.brightness = Math.max(0, Math.min(100, value));
	});

	async function backupConfig() {
		await message($t("settings.backup_config.prompt"), { title: $t("settings.backup_config.title"), buttons: { ok: $t("dialog.ok") } });
		if (await invoke("backup_config_directory")) {
			await message($t("settings.backup_config.success.prompt"), { title: $t("settings.backup_config.success.title"), buttons: { ok: $t("dialog.ok") } });
		}
	}

	async function restoreConfig() {
		await message($t("settings.restore_config.prompt"), { title: $t("settings.restore_config.title"), buttons: { ok: $t("dialog.ok") } });
		await invoke("restore_config_directory");
	}
</script>

<button
	class="px-3 py-1 text-sm text-neutral-300 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-neutral-600 rounded-lg"
	on:click={() => (showPopup = true)}
>
	{$t("settings.button")}
</button>

<svelte:window
	on:keydown={(event) => {
		if (event.key == "Escape") showPopup = false;
	}}
/>

<Popup show={showPopup} label={$t("settings.button")}>
	<svelte:fragment slot="header">
		<button class="mr-2 my-1 float-right text-xl text-neutral-300" on:click={() => (showPopup = false)} aria-label={$t("settings.close")}>✕</button>
		<h2 class="m-2 font-semibold text-xl text-neutral-300">{$t("settings.button")}</h2>
		<div class="flex flex-row mx-2 border-b border-neutral-700">
			<button class="px-6 py-2 text-sm rounded-t-lg {tab == "general" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "general")}>General</button>
			<button class="px-6 py-2 text-sm rounded-t-lg {tab == "device" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "device")}>Device</button>
			<button class="px-6 py-2 text-sm rounded-t-lg {tab == "scenes" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "scenes")}>Scenes</button>
			<button class="px-6 py-2 text-sm rounded-t-lg {tab == "style" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "style")}>Style</button>
			<button class="px-6 py-2 text-sm rounded-t-lg {tab == "advanced" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "advanced")}>Advanced</button>
		</div>
	</svelte:fragment>

	{#if $settings}
		<div class="flex flex-col items-center mt-4 mx-auto w-[360px] space-y-3 text-sm text-neutral-300">
		{#if tab == "general"}
			<div class="flex flex-row items-center space-x-2 w-full justify-center">
				<span class="text-neutral-400">Software version:</span>
				<span>{buildInfo?.match(/v([\d.]+)/)?.[1] ?? ""}</span>
				<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => invoke("open_url", { url: "https://github.com/x225franc/OpenStreamDock/releases" })}>Check for updates...</button>
			</div>
			<div class="flex flex-row items-center space-x-2">
				<label for="settings-language" class="text-neutral-400">{$t("settings.language")}</label>
				<div class="select-wrapper">
					<select bind:value={$settings.language} class="w-auto pr-10!" id="settings-language">
						<option value="de">Deutsch</option><option value="en">English</option><option value="es">Español</option><option value="fr">Français</option>
						<option value="pt_BR">Português (Brasil)</option><option value="sv">Svenska</option><option value="uk">Українська</option>
						<option value="zh_CN">中文</option><option value="ja">日本語</option><option value="ko">한국어</option>
					</select>
				</div>
			</div>
			<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.autolaunch} /><span>Power on (launch at startup)</span></label>
			<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.always_on_top} /><span>Always on top</span></label>
			<label class="flex items-center space-x-2 self-start ml-6"><input type="checkbox" bind:checked={$settings.background} /><span>Minimize (keep running in the background)</span></label>
			<button class="w-full px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => invoke("open_url", { url: "https://github.com/x225franc/OpenStreamDock#readme" })}>User Guide</button>
			<button class="w-full px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => resetDevice(false)}>Reset the current device</button>
			<button class="w-full px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => invoke("open_config_directory")}>Open application folder</button>
			<button class="w-full px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => resetDevice(true)}>Reset all devices</button>
			<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.updatecheck} /><span>Automatically detect and prompt (updates)</span></label>
		{:else if tab == "device"}
			<div class="flex flex-col w-full max-w-[560px] mx-auto space-y-4">
				<div class="flex items-center justify-between px-4 py-3 bg-neutral-900 border border-neutral-700 rounded-xl">
					<div class="flex flex-col">
						{#if Object.keys(devices).length > 1}
							<div class="select-wrapper"><select class="font-semibold" bind:value={deviceId} on:change={loadScenes}>{#each Object.values(devices) as d}<option value={d.id}>{d.name}</option>{/each}</select></div>
						{:else}
							<span class="font-semibold text-neutral-100">{devices[deviceId]?.name ?? "No device connected"}</span>
						{/if}
						<span class="text-xs text-neutral-400">Serial number {serial || "—"}</span>
					</div>
					<span class="flex items-center space-x-2 text-xs {deviceId ? "text-green-400" : "text-neutral-500"}"><span class="w-2 h-2 rounded-full {deviceId ? "bg-green-400" : "bg-neutral-500"}"></span><span>{deviceId ? "Connected" : "Not connected"}</span></span>
				</div>

				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-500">Display</div>
					<div class="flex items-center justify-between px-4 py-3">
						<span>Brightness</span>
						<div class="flex items-center space-x-3 w-64"><input type="range" min="0" max="100" bind:value={$settings.brightness} class="grow" /><span class="w-10 text-right tabular-nums text-neutral-300">{$settings.brightness}%</span></div>
					</div>
					<div class="flex items-center justify-between px-4 py-3">
						<span>Rotation</span>
						<div class="select-wrapper"><select class="w-auto pr-8!" bind:value={$settings.rotation}>
							<option value={0}>Default</option><option value={90}>90°</option><option value={180}>180°</option><option value={270}>270°</option>
						</select></div>
					</div>
				</div>

				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-500">Power</div>
					<div class="flex items-center justify-between px-4 py-3">
						<span>Turn the screens off after</span>
						<div class="select-wrapper"><select class="w-auto pr-8!" bind:value={$settings.sleep_timeout_minutes}>
							<option value={0}>Never</option><option value={1}>1 minute</option><option value={5}>5 minutes</option><option value={10}>10 minutes</option><option value={30}>30 minutes</option><option value={60}>60 minutes</option>
						</select></div>
					</div>
					<label class="flex items-center justify-between px-4 py-3 cursor-pointer">
						<span>Turn the screens off when the computer is locked</span>
						<span class="relative inline-flex"><input type="checkbox" class="sr-only peer" bind:checked={$settings.sleep_when_computer_locked} />
							<span class="w-10 h-5 bg-neutral-600 rounded-full peer-checked:bg-blue-600 transition-colors after:content-[''] after:absolute after:top-0.5 after:left-0.5 after:w-4 after:h-4 after:bg-white after:rounded-full after:transition-all peer-checked:after:translate-x-5"></span></span>
					</label>
				</div>

				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-500">Startup</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>Boot logo</span><span class="text-xs text-neutral-500">Image shown on the screens at power-up (320 × 240). Larger pictures are cropped and scaled automatically.</span>
							{#if logoMessage}<span class="text-xs" class:text-green-400={!logoError} class:text-red-400={logoError}>{logoMessage}</span>{/if}</div>
						<input type="file" accept="image/*" class="hidden" bind:this={logoInput} on:change={chooseLogo} />
						<button
							class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 border border-neutral-600 rounded-lg hover:bg-neutral-600 disabled:opacity-50 disabled:cursor-not-allowed"
							disabled={!deviceId.startsWith("mb-") || logoBusy}
							on:click={() => logoInput.click()}
						>
							{logoBusy ? "Uploading…" : "Replace…"}
						</button>
					</div>
				</div>

				{#if deviceId.startsWith("mb-")}
					<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
						<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-500">Diagnostics</div>
						<div class="flex items-center justify-between px-4 py-3">
							<div class="flex flex-col"><span>Key image test</span><span class="text-xs text-neutral-500">Draws a test pattern on the 6 keys, each at a different size (60, 64, 72, 80, 85, 96). Change the page to restore your icons.</span></div>
							<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 border border-neutral-600 rounded-lg hover:bg-neutral-600" on:click={() => invoke("key_image_test", { id: deviceId })}>Run</button>
						</div>
					</div>
				{/if}

				<div class="flex flex-col bg-neutral-900 border border-red-900/60 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-red-400/80">Reset</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>Reset this device</span><span class="text-xs text-neutral-500">Removes its profiles and actions</span></div>
						<button class="px-3 py-1.5 text-sm text-red-200 bg-red-950/40 hover:bg-red-900/50 border border-red-900/70 rounded-lg transition-colors" on:click={() => resetDevice(false)}>Reset</button>
					</div>
				</div>
			</div>
		{:else if tab == "scenes"}
			<div class="flex flex-col w-[320px] h-[300px] border border-neutral-700 rounded-lg overflow-hidden">
				<div class="grow overflow-auto">
					{#each profiles as name}
						<button class="block w-full text-left px-3 py-2 {selectedScene == name ? "bg-neutral-600" : "bg-neutral-700/40 hover:bg-neutral-700"}" on:click={() => (selectedScene = name)}>≡&nbsp; {name}</button>
					{/each}
				</div>
				<div class="flex flex-row space-x-1 p-1 border-t border-neutral-700 bg-neutral-800">
					<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={addScene} title="Add">＋</button>
					<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={removeScene} title="Remove">－</button>
					<span class="grow"></span>
					<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={duplicateScene} title="Duplicate">⧉</button>
					<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={renameScene} title="Rename">✎</button>
				</div>
			</div>
		{:else if tab == "style"}
			<div class="flex flex-col space-y-3 w-full">
				<span class="text-neutral-400">Global Font Settings:</span>
				<label class="flex items-center space-x-2"><input type="checkbox" bind:checked={$settings.title_hidden} /><span>Do Not Show Title</span></label>
				<div class="flex space-x-1">
					{#each [["top","Top"],["middle","Middle"],["bottom","Bottom"]] as [v, l]}
						<button class="px-3 py-1 rounded {$settings.title_position == v ? "bg-blue-600 text-white" : "bg-neutral-700"}" on:click={() => setStyle('title_position', v)}>{l}</button>
					{/each}
				</div>
				<input class="w-full" bind:value={$settings.title_font} placeholder="Font" />
				<div class="flex items-center space-x-2">
					<input type="number" min="6" max="40" class="w-16 px-1" bind:value={$settings.title_size} /><span>pt</span>
					<button class="px-3 py-1 rounded font-bold {$settings.title_bold ? "bg-blue-600" : "bg-neutral-700"}" on:click={() => setStyle('title_bold', true)}>B</button>
					<button class="px-3 py-1 rounded italic {$settings.title_italic ? "bg-blue-600" : "bg-neutral-700"}" on:click={() => setStyle('title_italic', true)}>I</button>
					<button class="px-3 py-1 rounded underline {$settings.title_underline ? "bg-blue-600" : "bg-neutral-700"}" on:click={() => setStyle('title_underline', true)}>U</button>
					<input type="color" bind:value={$settings.title_color} />
				</div>
				<div class="relative w-24 h-24 rounded-2xl bg-blue-700 border border-neutral-600 self-center">
					{#if !$settings.title_hidden}
						<span class="absolute inset-x-0 text-center {$settings.title_position == "top" ? "top-1" : $settings.title_position == "middle" ? "top-1/2 -translate-y-1/2" : "bottom-1"}"
							style="font-family:{$settings.title_font};font-size:{$settings.title_size}px;font-weight:{$settings.title_bold ? 700 : 400};font-style:{$settings.title_italic ? "italic" : "normal"};text-decoration:{$settings.title_underline ? "underline" : "none"};color:{$settings.title_color}">Preview</span>
					{/if}
				</div>
				<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={restoreStyle}>Restore</button>
				<span class="text-xs text-neutral-500">Settings are saved; applying them to the key images is not implemented yet.</span>
			</div>
		{:else}
			<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.developer} /><span>{$t("settings.developer")}</span></label>
			<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.disableelgato} /><span>{$t("settings.disableelgato")}</span></label>
			{#if !buildInfo?.split("</summary>")[0]?.includes("windows")}
				<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.separatewine} /><span>{$t("settings.separatewine")}</span></label>
			{/if}
		{/if}
		</div>
	{/if}

	<div class="ml-2">
		<div class="flex flex-row my-3 space-x-2">
			<button
				class="flex flex-row items-center px-2 py-1 text-sm text-neutral-300 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-neutral-600 rounded-lg"
				on:click={() => backupConfig()}
			>
				<ClockCounterClockwise class="mr-1" />
				{$t("settings.backup_config.button")}
			</button>
			<button
				class="flex flex-row items-center px-2 py-1 text-sm text-neutral-300 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-neutral-600 rounded-lg"
				on:click={() => restoreConfig()}
			>
				<ClockClockwise class="mr-1" />
				{$t("settings.restore_config.button")}
			</button>
			<button
				class="flex flex-row items-center px-2 py-1 text-sm text-neutral-300 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-neutral-600 rounded-lg"
				on:click={() => invoke("open_config_directory")}
			>
				<Gear class="mr-1" />
				{$t("settings.open_config")}
			</button>
			<button
				class="flex flex-row items-center px-2 py-1 text-sm text-neutral-300 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-neutral-600 rounded-lg"
				on:click={() => invoke("open_log_directory")}
			>
				<Scroll class="mr-1" />
				{$t("settings.open_logs")}
			</button>
		</div>

		<span class="text-xs text-neutral-400">
			{@html buildInfo}
		</span>
	</div>

	<svelte:fragment slot="footer">
		<div class="flex flex-row items-center mt-4 text-sm text-neutral-400">
			<span class="mr-1">
				{$t("settings.footer.1")}
				<button on:click={() => invoke("open_url", { url: "https://github.com/x225franc/OpenStreamDock" })} class="underline">{$t("settings.footer.2")}</button>
			</span>
			<Star weight="fill" fill="yellow" />
			<span class="mx-1">
				{$t("settings.footer.3")}
				<button on:click={() => invoke("open_url", { url: "https://github.com/nekename/OpenDeck" })} class="underline">{$t("settings.footer.4")}</button>
			</span>
			<Heart weight="fill" fill="fuchsia" />
			<span class="ml-1">{$t("settings.footer.5")}</span>
		</div>
	</svelte:fragment>
</Popup>
