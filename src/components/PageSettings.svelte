<script lang="ts">
	import { t } from "$lib/i18n";
	import type { ActionInstance } from "$lib/ActionInstance";

	import { invoke } from "@tauri-apps/api/core";
	import { onMount } from "svelte";

	export let instance: ActionInstance;
	export let device: string;

	// How many pages the profile has: the choice of a number is limited to them.
	let pageCount = 1;
	async function count() {
		const profiles: string[] = await invoke("get_profiles", { device });
		const current: string = (await invoke<{ id: string }>("get_selected_profile", { device })).id;
		const folder = current.includes("/") ? current.split("/")[0] : "";
		pageCount = folder ? profiles.filter((id) => id.startsWith(`${folder}/Page `)).length : 1;
	}
	onMount(count);

	$: goto = instance.action.uuid == "com.hotspot.streamdock.page.goto";
	$: index = Number((instance.settings as any)?.PageIndex) || 1;
	$: showNumber = (instance.settings as any)?.ShowPageNum !== false;

	async function save(patch: object) {
		instance.settings = { ...(instance.settings as object), ...patch };
		await invoke("set_instance_settings", { context: instance.context, settings: instance.settings });
	}
</script>

<div class="flex flex-row items-center px-6 pb-3 space-x-3 text-sm text-neutral-300">
	{#if goto}
		<label for="page-index" class="w-24 text-right">{$t("page_settings.page")}</label>
		<div class="select-wrapper grow">
			<select id="page-index" value={index} on:change={(event) => save({ PageIndex: Number(event.currentTarget.value) })}>
				{#each Array.from({ length: Math.max(pageCount, index) }, (_, i) => i + 1) as number}
					<option value={number}>Page {number}</option>
				{/each}
			</select>
		</div>
	{:else}
		<span class="w-24 text-right">{$t("page_settings.display")}</span>
		<label class="flex items-center space-x-2 grow">
			<input type="checkbox" checked={showNumber} on:change={(event) => save({ ShowPageNum: event.currentTarget.checked })} />
			<span>{$t("page_settings.show_the_page_number")}</span>
		</label>
	{/if}
</div>
