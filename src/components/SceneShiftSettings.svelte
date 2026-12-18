<script lang="ts">
	import type { ActionInstance } from "$lib/ActionInstance";

	import { invoke } from "@tauri-apps/api/core";
	import { onMount } from "svelte";

	export let instance: ActionInstance;
	export let device: string;

	let profiles: string[] = [];
	onMount(async () => (profiles = await invoke("get_profiles", { device })));

	$: value = (instance.settings as any)?.profile || "NextScene";

	async function change(event: Event) {
		const profile = (event.currentTarget as HTMLSelectElement).value;
		instance.settings = { ...(instance.settings as object), profile };
		await invoke("set_instance_settings", { context: instance.context, settings: instance.settings });
	}
</script>

<div class="flex flex-row items-center px-6 pb-3 space-x-3 text-sm text-neutral-300">
	<label for="scene-shift-target" class="w-24 text-right">Scene:</label>
	<div class="select-wrapper grow">
		<select id="scene-shift-target" {value} on:change={change}>
			<option value="NextScene">Next scene</option>
			<option value="PreviousScene">Previous scene</option>
			{#each profiles as id}
				<option value={id}>{id}</option>
			{/each}
		</select>
	</div>
</div>
