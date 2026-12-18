<script lang="ts">
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";

	import { initPortBase } from "$lib/ports";
	import { inspectedParentAction } from "$lib/propertyInspector";
	import { actionList, deviceSelector, profileManager } from "$lib/singletons";

	import ActionList from "../components/ActionList.svelte";
	import DeviceIcon from "../components/DeviceIcon.svelte";
	import DeviceSelector from "../components/DeviceSelector.svelte";
	import DeviceView from "../components/DeviceView.svelte";
	import NoDevicesDetected from "../components/NoDevicesDetected.svelte";
	import ParentActionView from "../components/ParentActionView.svelte";
	import PageSelector from "../components/PageSelector.svelte";
	import PluginManager from "../components/PluginManager.svelte";
	import ProfileManager from "../components/ProfileManager.svelte";
	import PropertyInspectorView from "../components/PropertyInspectorView.svelte";
	import SettingsView from "../components/SettingsView.svelte";

	let devices: { [id: string]: DeviceInfo } = {};
	let selectedDevice: string;
	let selectedProfiles: { [id: string]: Profile } = {};

	initPortBase();
</script>

<svelte:window on:dragover={(event) => event.preventDefault()} on:drop={(event) => event.preventDefault()} />

<div class="flex flex-row h-screen">
	<aside class="flex flex-col w-[200px] shrink-0 bg-neutral-900 border-r border-neutral-800!" class:hidden={$inspectedParentAction}>
		<div class="flex flex-row items-center justify-center space-x-2 p-3 border-b border-neutral-800!">
			<PluginManager />
			<SettingsView />
		</div>
		<div class="grow min-h-0">
			{#key selectedDevice}
				{#if selectedDevice && devices[selectedDevice]}
					<ProfileManager sidebar bind:device={devices[selectedDevice]} bind:profile={selectedProfiles[selectedDevice]} bind:this={$profileManager} />
				{/if}
			{/key}
		</div>
		<div class="device-panel flex flex-col px-0.5 pt-3 pb-4 border-t border-neutral-800!">
			<div class="mb-3 text-center text-lg font-semibold text-neutral-200">Device</div>
			<DeviceSelector bind:devices bind:value={selectedDevice} bind:selectedProfiles bind:this={$deviceSelector} />
			{#if selectedDevice && devices[selectedDevice]}
				<div class="mt-5 px-2.5">
					<DeviceIcon kind={selectedDevice.startsWith("mb-") ? "n3e" : "generic"} rows={devices[selectedDevice].rows} columns={devices[selectedDevice].columns} />
				</div>
			{/if}
		</div>
	</aside>
	<div class="flex flex-col grow min-w-0">
		{#if Object.keys(devices).length > 0 && selectedProfiles}
			{#if $inspectedParentAction}
				<ParentActionView bind:profile={selectedProfiles[selectedDevice]} />
			{/if}

			{#each Object.entries(devices) as [id, device]}
				{#if device && selectedProfiles[id]}
					<DeviceView bind:device bind:profile={selectedProfiles[id]} bind:selectedDevice />
				{/if}
			{/each}

			{#if selectedProfiles[selectedDevice] && devices[selectedDevice] && !$inspectedParentAction}
				<PageSelector bind:device={devices[selectedDevice]} bind:profile={selectedProfiles[selectedDevice]} />
			{/if}

			{#if selectedProfiles[selectedDevice]}
				<PropertyInspectorView bind:device={devices[selectedDevice]} bind:profile={selectedProfiles[selectedDevice]} />
			{/if}
		{:else}
			<NoDevicesDetected />
		{/if}
	</div>

	<ActionList bind:this={$actionList} />
</div>

<style>
	/* Device picker in the sidebar: a full-width bordered box, like Stream Dock's. */
	.device-panel :global(.select-device-wrapper) {
		width: 100%;
	}
	.device-panel :global(.select-device-wrapper select) {
		width: 100% !important;
		padding: 0.4rem 1.75rem 0.4rem 0.5rem;
		font-size: 0.75rem;
		font-weight: 400;
		text-align: center;
		border: 1px solid var(--color-neutral-600);
		border-radius: 0;
		background-color: var(--color-neutral-700);
	}
</style>
