<script lang="ts">
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";

	import { t } from "$lib/i18n";
	import { profileManager } from "$lib/singletons";

	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";
	import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

	export let devices: { [id: string]: DeviceInfo } = {};
	export let value: string;
	export let selectedProfiles: { [id: string]: Profile } = {};

	let registered: string[] = [];
	$: {
		if (!value || !devices[value]) value = Object.keys(devices).sort()[0];
		for (const [id, device] of Object.entries(devices)) {
			if (!registered.includes(id)) {
				(async () => {
					let profile: Profile = await invoke("get_selected_profile", { device: device.id });
					selectedProfiles[id] = profile;
					await invoke("set_selected_profile", { device: id, id: profile.id });
				})();
				registered.push(id);
			}
		}
	}

	export function reloadProfiles() {
		registered = [];
	}

	listen("switch_profile", async ({ payload: requested }: { payload: { device: string; profile: string } }) => {
		// Only an existing profile is shown: asking for a missing one used to create an empty profile. A profile with pages opens on its first page.
		const known: string[] = await invoke("get_profiles", { device: requested.device });
		const target = requested.profile.startsWith("__folder_") || known.includes(requested.profile) ? requested.profile : known.includes(`${requested.profile}/Page 1`) ? `${requested.profile}/Page 1` : null;
		if (!target) {
			console.warn(`Switch Profile: no profile named "${requested.profile}" on ${requested.device}`);
			return;
		}
		const payload = { device: requested.device, profile: target };
		if (payload.device == value) {
			$profileManager?.setProfile(payload.profile);
		} else {
			await invoke("set_selected_profile", { device: payload.device, id: payload.profile });
			selectedProfiles[payload.device] = await invoke("get_selected_profile", { device: payload.device });
		}
	});

	let gotEvent = false;
	listen("devices", ({ payload }: { payload: { [id: string]: DeviceInfo } }) => {
		gotEvent = true;
		devices = payload;
	}).then(async () => {
		const current: { [id: string]: DeviceInfo } = await invoke("get_devices");
		if (!gotEvent) devices = current;
	});

	let buildInfo: string;
	(async () => (buildInfo = await invoke("get_build_info")))();
	const window = getCurrentWindow();
	let sizedOnce = false;

	$: {
		if (devices[value]) {
			const effectiveCols = Math.min(Math.max(devices[value].columns, devices[value].encoders, devices[value].touchpoints), 8);
			const effectiveRows = Math.min(devices[value].rows + Math.min(devices[value].encoders, 1) + Math.min(devices[value].touchpoints, 1), 4);
			const idealWidth = effectiveCols * 132 + 416;
			const idealHeight = effectiveRows * 132 + 384 + (buildInfo?.split("</summary>")[0]?.includes("darwin") ? 28 : 0);
			(async () => {
				// Default window size matches Stream Dock (1201x801); larger devices may need more room. No hard minimum is imposed.
				const exact = value.startsWith("mb-"); // Mirabox devices use exactly the Stream Dock size.
				const width = exact ? 1201 : Math.min(Math.max(idealWidth, 1201), screen.availWidth);
				const height = exact ? 801 : Math.min(Math.max(idealHeight, 801), screen.availHeight);
				await window.setMinSize(exact ? new LogicalSize(1201, 801) : new LogicalSize(800, 600));
				if (!sizedOnce) {
					sizedOnce = true;
					await window.setSize(new LogicalSize(width, height));
				}
			})();
		}
	}

	let measure: HTMLSpanElement;
	let selectWidth = 0;
	$: if (value && measure && devices[value]) {
		measure.textContent = devices[value].name;
		selectWidth = measure.offsetWidth + 20;
	}
</script>

{#if Object.keys(devices).length > 0}
	<div class="select-device-wrapper">
		<span bind:this={measure} class="invisible fixed whitespace-pre pointer-events-none text-xl font-semibold" aria-hidden="true"></span>
		<select bind:value style:width="{selectWidth}px" aria-label={$t("device_selector.device")}>
			<option value="" disabled selected>{$t("device_selector.choose_device")}</option>

			{#each Object.entries(devices).sort() as [id, device]}
				<option value={id}>{device.name}</option>
			{/each}
		</select>
	</div>
{/if}
