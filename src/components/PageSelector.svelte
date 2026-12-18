<script lang="ts">
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";

	import { profileManager } from "$lib/singletons";

	import { invoke } from "@tauri-apps/api/core";

	export let device: DeviceInfo;
	export let profile: Profile;

	// A profile with several pages is stored as "Name/Page 1", "Name/Page 2", ... A plain profile has a single page.
	const PAGE = /^(.*)\/Page (\d+)$/;
	let pages: { id: string; number: number }[] = [];
	let group = "";

	async function refresh(id: string) {
		const match = PAGE.exec(id);
		group = match ? match[1] : id;
		if (!match) {
			pages = [{ id, number: 1 }];
			return;
		}
		const all: string[] = await invoke("get_profiles", { device: device.id });
		pages = all
			.map((p) => PAGE.exec(p))
			.filter((m): m is RegExpExecArray => !!m && m[1] == group)
			.map((m) => ({ id: m[0], number: parseInt(m[2]) }))
			.sort((a, b) => a.number - b.number);
	}
	$: if (profile?.id) refresh(profile.id);

	async function addPage() {
		const manager = $profileManager;
		if (!manager) return;
		let next = Math.max(...pages.map((p) => p.number)) + 1;
		if (!PAGE.test(profile.id)) {
			// Turn a single-page profile into "Name/Page 1" before adding the second page.
			await invoke("rename_profile", { device: device.id, oldId: profile.id, newId: `${profile.id}/Page 1`, retain: false });
			await manager.refresh();
			next = 2;
		}
		await manager.setProfile(`${group}/Page ${next}`);
	}
</script>

<div class="flex flex-row items-center justify-center space-x-2 py-3" role="tablist" aria-label="Pages">
	{#each pages as page}
		<button
			role="tab"
			aria-selected={page.id == profile.id}
			class="w-8 h-8 rounded-md text-sm border border-neutral-600 transition-colors"
			class:bg-neutral-300={page.id == profile.id}
			class:text-neutral-900={page.id == profile.id}
			class:text-neutral-400={page.id != profile.id}
			class:hover:bg-neutral-700={page.id != profile.id}
			on:click={() => $profileManager?.setProfile(page.id)}
		>
			{page.number}
		</button>
	{/each}
	<button class="w-8 h-8 rounded-md text-xl leading-none border border-neutral-400 text-neutral-300 hover:bg-neutral-700 transition-colors" on:click={addPage} aria-label="Add page">+</button>
</div>
