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
	import { ask, message } from "$lib/dialog";

	import type { DeviceInfo } from "$lib/DeviceInfo";
	import { onMount } from "svelte";

	let tab: "general" | "device" | "style" | "backups" | "advanced" | "debug" | "thanks" = "general";
	let devices: { [id: string]: DeviceInfo } = {};
	let deviceId = "";
	async function loadDevices() {
		devices = await invoke("get_devices");
		if (!devices[deviceId]) deviceId = Object.keys(devices)[0] ?? "";
	}
	$: if (showPopup) loadDevices();
	let fontList: string[] = [];
	onMount(async () => {
		const found: string[] = await invoke("get_fonts");
		fontList = [...new Set([...found, "Segoe UI"])].sort((a, b) => a.localeCompare(b));
	});
	$: if ($settings?.title_font && fontList.length && !fontList.includes($settings.title_font)) fontList = [...fontList, $settings.title_font];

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
			logoMessage = $t("settings.logo_sent");
			// The device needs a moment to store the picture; refreshing right away would interrupt it.
			await new Promise((resolve) => setTimeout(resolve, 5000));
			await invoke("reset_devices", { id: deviceId });
			logoMessage = $t("settings.logo_done");
		} catch (error) {
			logoError = true;
			logoMessage = $t("settings.failed", { error });
		} finally {
			logoBusy = false;
		}
	}

	$: serial = deviceId.startsWith("mb-") ? deviceId.slice(3) : deviceId;
	// Only clears and redraws the screens (nothing is deleted), so there is nothing to confirm.
	async function refreshDevice(all: boolean) {
		await invoke("reset_devices", { id: all ? null : deviceId });
	}
	async function factoryReset() {
		const question = $t("settings.factory_question");
		if (!(await ask(question, { title: $t("settings.factory_reset"), kind: "warning", okLabel: $t("dialog.yes"), cancelLabel: $t("dialog.no") }))) return;
		await invoke("factory_reset");
		location.reload();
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

	// The knob works the value out in the backend; this only keeps the slider in step with it.
	listen("brightness_changed", ({ payload }: { payload: number }) => {
		if ($settings && $settings.brightness != payload) $settings.brightness = payload;
	});

	async function backupConfig() {
		await message($t("settings.backup_config.prompt"), { title: $t("settings.backup_config.title"), buttons: { ok: $t("dialog.ok") } });
		if (await invoke("backup_config_directory")) {
			await message($t("settings.backup_config.success.prompt"), { title: $t("settings.backup_config.success.title"), buttons: { ok: $t("dialog.ok") } });
		}
	}

	async function restoreConfig() {
		backupError = "";
		if (!(await ask($t("settings.restore_question"), { title: $t("settings.restore_backup_title"), kind: "warning", okLabel: $t("dialog.yes"), cancelLabel: $t("dialog.no") }))) return;
		try {
			await invoke("restore_config_directory");
		} catch (error) {
			backupError = `${error}`;
		}
	}
	let backupError = "";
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
			<button class="px-4 py-2 text-sm rounded-t-lg {tab == "general" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "general")}>{$t("settings.general")}</button>
			<button class="px-4 py-2 text-sm rounded-t-lg {tab == "device" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "device")}>{$t("device_selector.device")}</button>
			<button class="px-4 py-2 text-sm rounded-t-lg {tab == "style" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "style")}>{$t("settings.style")}</button>
			<button class="px-4 py-2 text-sm rounded-t-lg {tab == "backups" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "backups")}>{$t("settings.backups")}</button>
			<button class="px-4 py-2 text-sm rounded-t-lg {tab == "advanced" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "advanced")}>{$t("settings.advanced")}</button>
			<button class="px-4 py-2 text-sm rounded-t-lg {tab == "debug" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "debug")}>{$t("settings.debug")}</button>
			<button class="px-4 py-2 text-sm rounded-t-lg {tab == "thanks" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}" on:click={() => (tab = "thanks")}>{$t("settings.thanks")}</button>
		</div>
	</svelte:fragment>

	{#if $settings}
		<div class="flex flex-col items-center mt-4 mx-auto w-[360px] space-y-3 text-sm text-neutral-300">
		{#if tab == "general"}
			<div class="flex flex-row items-center space-x-2 w-full justify-center">
				<span class="text-neutral-400">{$t("settings.software_version")}</span>
				<span>{buildInfo?.match(/v([\d.]+)/)?.[1] ?? ""}</span>
				<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => invoke("open_url", { url: "https://github.com/x225franc/OpenStreamDock/releases" })}>{$t("settings.check_for_updates")}</button>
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
			<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.autolaunch} /><span>{$t("settings.power_on_launch_at_startup")}</span></label>
			<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.always_on_top} /><span>{$t("settings.always_on_top")}</span></label>
			<label class="flex items-center space-x-2 self-start ml-6"><input type="checkbox" bind:checked={$settings.background} /><span>{$t("settings.minimize_keep_running_in_the_background")}</span></label>
			<button class="w-full px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => invoke("open_url", { url: "https://github.com/x225franc/OpenStreamDock#readme" })}>{$t("settings.user_guide")}</button>
			<button class="w-full px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => refreshDevice(false)}>{$t("settings.refresh_the_current_device")}</button>
			<button class="w-full px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => invoke("open_config_directory")}>{$t("settings.open_application_folder")}</button>
			<button class="w-full px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => refreshDevice(true)}>{$t("settings.refresh_all_devices")}</button>
			<button class="w-full px-3 py-1.5 text-sm text-red-200 bg-red-950/40 hover:bg-red-900/50 border border-red-900/70 rounded-lg transition-colors" on:click={factoryReset}>{$t("settings.restore_factory_settings")}</button>
			<label class="flex items-center space-x-2 self-start"><input type="checkbox" bind:checked={$settings.updatecheck} /><span>{$t("settings.automatically_detect_and_prompt_updates")}</span></label>
		{:else if tab == "device"}
			<div class="flex flex-col w-full max-w-[560px] mx-auto space-y-4">
				<div class="flex items-center justify-between px-4 py-3 bg-neutral-900 border border-neutral-700 rounded-xl">
					<div class="flex flex-col">
						{#if Object.keys(devices).length > 1}
							<div class="select-wrapper"><select class="font-semibold" bind:value={deviceId}>{#each Object.values(devices) as d}<option value={d.id}>{d.name}</option>{/each}</select></div>
						{:else}
							<span class="font-semibold text-neutral-100">{devices[deviceId]?.name ?? "No device connected"}</span>
						{/if}
						<span class="text-xs text-neutral-400">Serial number {serial || "—"}</span>
					</div>
					<span class="flex items-center space-x-2 text-xs {deviceId ? "text-green-400" : "text-neutral-500"}"><span class="w-2 h-2 rounded-full {deviceId ? "bg-green-400" : "bg-neutral-500"}"></span><span>{deviceId ? "Connected" : "Not connected"}</span></span>
				</div>

				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-500">{$t("settings.display")}</div>
					<div class="flex items-center justify-between px-4 py-3">
						<span>{$t("settings.brightness_2")}</span>
						<div class="flex items-center space-x-3 w-64"><input type="range" min="0" max="100" bind:value={$settings.brightness} class="grow" /><span class="w-10 text-right tabular-nums text-neutral-300">{$settings.brightness}%</span></div>
					</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col pr-4">
							<span>{$t("settings.knob_compensation")}</span>
							<span class="text-xs text-neutral-500">{$t("settings.the_device_drops_knob_turns_when")}</span>
						</div>
						<div class="select-wrapper"><select class="w-auto pr-8!" bind:value={$settings.knob_boost}>
							<option value={1}>{$t("settings.off_exact")}</option><option value={2}>×2</option><option value={3}>×3</option><option value={4}>×4</option><option value={5}>×5</option>
						</select></div>
					</div>
					<div class="flex items-center justify-between px-4 py-3">
						<span>{$t("settings.rotation_2")}</span>
						<div class="select-wrapper"><select class="w-auto pr-8!" bind:value={$settings.rotation}>
							<option value={0}>{$t("settings.default")}</option><option value={90}>90°</option><option value={180}>180°</option><option value={270}>270°</option>
						</select></div>
					</div>
				</div>

				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-500">{$t("settings.power")}</div>
					<div class="flex items-center justify-between px-4 py-3">
						<span>{$t("settings.turn_the_screens_off_after")}</span>
						<div class="select-wrapper"><select class="w-auto pr-8!" bind:value={$settings.sleep_timeout_minutes}>
							<option value={0}>{$t("settings.never")}</option><option value={1}>{$t("settings.1_minute")}</option><option value={5}>{$t("settings.5_minutes")}</option><option value={10}>{$t("settings.10_minutes")}</option><option value={30}>{$t("settings.30_minutes")}</option><option value={60}>{$t("settings.60_minutes")}</option>
						</select></div>
					</div>
					<label class="flex items-center justify-between px-4 py-3 cursor-pointer">
						<span>{$t("settings.turn_the_screens_off_when_the")}</span>
						<span class="relative inline-flex"><input type="checkbox" class="sr-only peer" bind:checked={$settings.sleep_when_computer_locked} />
							<span class="w-10 h-5 bg-neutral-600 rounded-full peer-checked:bg-blue-600 transition-colors after:content-[''] after:absolute after:top-0.5 after:left-0.5 after:w-4 after:h-4 after:bg-white after:rounded-full after:transition-all peer-checked:after:translate-x-5"></span></span>
					</label>
				</div>

				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-500">{$t("settings.startup")}</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>{$t("settings.boot_logo")}</span><span class="text-xs text-neutral-500">{$t("settings.image_shown_on_the_screens_at")}</span>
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


				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("settings.refresh")}</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>{$t("settings.refresh_this_device")}</span><span class="text-xs text-neutral-500">{$t("settings.clears_and_redraws_its_screens_nothing")}</span></div>
						<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => refreshDevice(false)}>{$t("settings.refresh")}</button>
					</div>
				</div>

				<div class="flex flex-col bg-neutral-900 border border-red-900/60 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-red-400/80">{$t("settings.factory_reset")}</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>{$t("settings.restore_factory_settings")}</span><span class="text-xs text-neutral-500">{$t("settings.deletes_every_profile_and_image_restores")}</span></div>
						<button class="px-3 py-1.5 text-sm text-red-200 bg-red-950/40 hover:bg-red-900/50 border border-red-900/70 rounded-lg transition-colors" on:click={factoryReset}>{$t("settings.restore")}</button>
					</div>
				</div>
			</div>
		{:else if tab == "style"}
			<div class="flex flex-col space-y-3 w-full">
				<span class="text-neutral-400">{$t("settings.global_font_settings")}</span>
				<label class="flex items-center space-x-2"><input type="checkbox" bind:checked={$settings.title_hidden} /><span>{$t("settings.do_not_show_title")}</span></label>
				<div class="flex space-x-1">
					{#each [["top","Top"],["middle","Middle"],["bottom","Bottom"]] as [v, l]}
						<button class="px-3 py-1 rounded {$settings.title_position == v ? "bg-blue-600 text-white" : "bg-neutral-700"}" on:click={() => setStyle('title_position', v)}>{l}</button>
					{/each}
				</div>
				<div class="select-wrapper">
					<select class="w-full" bind:value={$settings.title_font}>
						{#each fontList as font}<option value={font} style="font-family:{font}">{font}</option>{/each}
					</select>
				</div>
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
							style="font-family:{$settings.title_font};font-size:{$settings.title_size}px;font-weight:{$settings.title_bold ? 700 : 400};font-style:{$settings.title_italic ? "italic" : "normal"};text-decoration:{$settings.title_underline ? "underline" : "none"};color:{$settings.title_color}">{$t("settings.preview")}</span>
					{/if}
				</div>
				<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={restoreStyle}>{$t("settings.restore")}</button>
				<span class="text-xs text-neutral-500">{$t("settings.applies_to_every_key_title_except")}</span>
			</div>
		{:else if tab == "backups"}
			<div class="flex flex-col w-full space-y-3">
				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("settings.backup_restore")}</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>{$t("settings.backup")}</span><span class="text-xs text-neutral-500">{$t("settings.saves_your_profiles_images_and_settings")}</span></div>
						<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={backupConfig}><span class="flex items-center"><ClockCounterClockwise class="mr-1" />{$t("settings.backup")}</span></button>
					</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>{$t("settings.restore")}</span><span class="text-xs text-neutral-500">{$t("settings.replaces_everything_with_a_backup_file")}</span>{#if backupError}<span class="text-xs text-red-300">{backupError}</span>{/if}</div>
						<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={restoreConfig}><span class="flex items-center"><ClockClockwise class="mr-1" />{$t("settings.restore")}</span></button>
					</div>
				</div>
				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("settings.folders")}</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>{$t("settings.configuration_folder")}</span><span class="text-xs text-neutral-500">{$t("settings.profiles_images_plugins_and_settings")}</span></div>
						<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => invoke("open_config_directory")}><span class="flex items-center"><Gear class="mr-1" />{$t("settings.open")}</span></button>
					</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>{$t("settings.logs_folder")}</span><span class="text-xs text-neutral-500">{$t("settings.useful_when_reporting_a_problem")}</span></div>
						<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => invoke("open_log_directory")}><span class="flex items-center"><Scroll class="mr-1" />{$t("settings.open")}</span></button>
					</div>
				</div>
			</div>
		{:else if tab == "debug"}
			<div class="flex flex-col w-full space-y-3">
				{#if deviceId.startsWith("mb-")}
					<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
						<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-500">{$t("settings.diagnostics")}</div>
						<div class="flex items-center justify-between px-4 py-3">
							<div class="flex flex-col"><span>{$t("settings.key_image_test")}</span><span class="text-xs text-neutral-500">{$t("settings.draws_a_test_pattern_on_the")}</span></div>
							<button class="px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 border border-neutral-600 rounded-lg hover:bg-neutral-600" on:click={() => invoke("key_image_test", { id: deviceId })}>{$t("settings.run")}</button>
						</div>
					</div>
				{/if}
				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("settings.build_information")}</div>
					<div class="px-4 py-3 text-xs text-neutral-400 break-words">{@html buildInfo}</div>
				</div>
			</div>
		{:else if tab == "thanks"}
			<div class="flex flex-col w-full space-y-3">
				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("settings.authors")}</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>Alpha Malick DIAWARA</span><span class="text-xs text-neutral-500">{$t("settings.author_of_openstreamdock")}</span></div>
						<button on:click={() => invoke("open_url", { url: "https://github.com/x225franc" })} class="underline text-neutral-300">x225franc</button>
					</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>Claude (Anthropic)</span><span class="text-xs text-neutral-500">{$t("settings.co_author_of_openstreamdock")}</span></div>
						<button on:click={() => invoke("open_url", { url: "https://claude.com/claude-code" })} class="underline text-neutral-300">Claude Code</button>
					</div>
					<div class="flex items-center justify-between px-4 py-3">
						<div class="flex flex-col"><span>Aman Khanna</span><span class="text-xs text-neutral-500">{$t("settings.original_author_of_opendeck_which_openstreamdock")}</span></div>
						<button on:click={() => invoke("open_url", { url: "https://github.com/nekename/OpenDeck" })} class="underline text-neutral-300">nekename</button>
					</div>
				</div>
				<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl">
					<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("settings.thanks")}</div>
					<div class="flex flex-row items-center px-4 py-3 text-sm text-neutral-300">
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
				</div>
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

</Popup>
