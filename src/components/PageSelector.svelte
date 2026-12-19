<script lang="ts">
	import { t } from "$lib/i18n";
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";

	import { profileManager } from "$lib/singletons";
	import { writable } from "svelte/store";

	import { ask } from "$lib/dialog";
	import { invoke } from "@tauri-apps/api/core";

	export let device: DeviceInfo;
	export let profile: Profile;

	// A profile with several pages is stored as "Name/Page 1", "Name/Page 2", ... A plain profile has a single page.
	const PAGE = /^(.*)\/Page (\d+)$/;
	let pages: { id: string; number: number }[] = [];
	let group = "";

	// Stream Dock's page context menu: copy, paste and delete a page.
	let menu: { x: number; y: number; page: { id: string; number: number } } | null = null;
	const copiedPage = writable<string | null>(null);

	function openMenu(event: MouseEvent, page: { id: string; number: number }) {
		event.preventDefault();
		event.stopPropagation();
		menu = { x: event.clientX, y: event.clientY, page };
	}

	function copyPage() {
		if (menu) $copiedPage = menu.page.id;
		menu = null;
	}

	async function pastePage() {
		const manager = $profileManager;
		if (!menu || !manager || !$copiedPage || $copiedPage == menu.page.id) return (menu = null);
		const target = menu.page.id;
		menu = null;
		await invoke("replace_profile", { device: device.id, source: $copiedPage, target });
		await manager.setProfile(target);
	}

	async function deletePage() {
		if (!menu) return;
		const removed = menu.page;
		menu = null;
		await confirmAndRemove(removed);
	}

	async function confirmAndRemove(removed: { id: string; number: number } | undefined) {
		if (!removed || pages.length < 2) return;
		if (!(await ask($t("page_selector.delete_page_question", { number: removed.number }), { title: $t("page_selector.delete_page"), kind: "warning", okLabel: $t("dialog.yes"), cancelLabel: $t("dialog.no") }))) return;
		await removePage(removed);
	}

	async function removePage(removed: { id: string; number: number }) {
		const manager = $profileManager;
		if (!manager) return;
		const index = pages.findIndex((p) => p.id == removed.id);
		const remaining = pages.filter((p) => p.id != removed.id);
		if (profile.id == removed.id) await manager.setProfile(remaining[Math.max(0, index - 1)].id);
		await invoke("delete_profile", { device: device.id, profile: removed.id });
		// Close the gap so pages stay numbered 1..N.
		for (const [i, p] of remaining.entries()) {
			if (p.number != i + 1) await invoke("rename_profile", { device: device.id, oldId: p.id, newId: `${group}/Page ${i + 1}`, retain: false });
		}
		await manager.refresh();
		const current = remaining.findIndex((p) => p.id == profile.id);
		await manager.setProfile(`${group}/Page ${(current < 0 ? Math.max(0, index - 1) : current) + 1}`);
	}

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
		let next = pages.length ? Math.max(...pages.map((p) => p.number)) + 1 : 2;
		if (!PAGE.test(profile.id)) {
			// Turn a single-page profile into "Name/Page 1" before adding the second page.
			await invoke("rename_profile", { device: device.id, oldId: profile.id, newId: `${profile.id}/Page 1`, retain: false });
			await manager.refresh();
			next = 2;
		}
		await manager.setProfile(`${group}/Page ${next}`);
	}
</script>

<div class="flex flex-row items-center justify-center space-x-2 py-3" role="tablist" aria-label={$t("page_selector.pages")}>
	{#each pages as page, i}
		<button
			role="tab"
			aria-selected={page.id == profile.id}
			class="flex items-center justify-center w-8 h-8 p-0 rounded-md text-sm border border-neutral-600 transition-colors"
			class:bg-neutral-300={page.id == profile.id}
			class:text-neutral-900={page.id == profile.id}
			class:text-neutral-400={page.id != profile.id}
			class:hover:bg-neutral-700={page.id != profile.id}
			on:click={() => $profileManager?.setProfile(page.id)}
			on:contextmenu={(e) => openMenu(e, page)}
		>
			{i + 1}
		</button>
	{/each}
	<button class="flex items-center justify-center w-8 h-8 p-0 rounded-md border border-neutral-400 text-neutral-300 hover:bg-neutral-700 transition-colors" on:click={addPage} aria-label={$t("page_selector.add_page")} title={$t("profile_manager.add_a_page")}>
		<svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M7 1.5v11M1.5 7h11" /></svg>
	</button>
	<button
		class="flex items-center justify-center w-8 h-8 p-0 rounded-md border border-neutral-400 text-neutral-300 hover:bg-neutral-700 transition-colors disabled:opacity-40 disabled:hover:bg-transparent"
		disabled={pages.length < 2}
		on:click={() => confirmAndRemove(pages.find((p) => p.id == profile.id) ?? pages[pages.length - 1])}
		aria-label={$t("page_selector.delete_page")}
		title={$t("page_selector.delete_this_page")}
	>
		<svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M1.5 7h11" /></svg>
	</button>
</div>

<svelte:window on:click={() => (menu = null)} on:keydown={(e) => e.key == "Escape" && (menu = null)} />

{#if menu}
	<div class="fixed z-50 w-36 py-1 text-sm text-neutral-100 bg-neutral-700 border border-neutral-600 shadow-lg" style="left:{menu.x}px;top:{menu.y - 96}px" role="menu" tabindex="-1" on:click|stopPropagation on:keydown={() => {}}>
		<button class="block w-full px-4 py-1.5 text-left hover:bg-blue-600" on:click={copyPage}>{$t("page_selector.page_copy")}</button>
		<button class="block w-full px-4 py-1.5 text-left hover:bg-blue-600 disabled:text-neutral-500 disabled:hover:bg-transparent" disabled={!$copiedPage || $copiedPage == menu.page.id} on:click={pastePage}>{$t("page_selector.page_paste")}</button>
		<div class="my-1 border-t border-neutral-500"></div>
		<button class="block w-full px-4 py-1.5 text-left hover:bg-blue-600 disabled:text-neutral-500 disabled:hover:bg-transparent" disabled={pages.length < 2} on:click={deletePage}>{$t("page_selector.page_deletion")}</button>
	</div>
{/if}
