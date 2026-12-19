<script lang="ts">
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";

	import Browsers from "phosphor-svelte/lib/Browsers";
	import Copy from "phosphor-svelte/lib/Copy";
	import FloppyDisk from "phosphor-svelte/lib/FloppyDisk";
	import DownloadSimple from "phosphor-svelte/lib/DownloadSimple";
	import Pencil from "phosphor-svelte/lib/Pencil";
	import UploadSimple from "phosphor-svelte/lib/UploadSimple";
	import Trash from "phosphor-svelte/lib/Trash";
	import Popup from "./Popup.svelte";

	import { t } from "$lib/i18n";
	import { inspectedInstance } from "$lib/propertyInspector";

	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";
	import { ask, message } from "$lib/dialog";
	import { onDestroy, tick } from "svelte";

	let folders: { [name: string]: string[] } = {};
	let value: string;
	async function getProfiles(device: DeviceInfo) {
		let profiles: string[] = await invoke("get_profiles", { device: device.id });
		folders = {};
		for (const id of profiles) {
			// The profiles behind Create Folder keys are reached from their key, not from the list.
			if (id.startsWith("__folder_")) continue;
			let folder = id.includes("/") ? id.split("/")[0] : "";
			if (folders[folder]) folders[folder].push(id);
			else folders[folder] = [id];
		}
		profile = await invoke("get_selected_profile", { device: device.id });
		value = profile.id;
		oldValue = value;
	}

	export let device: DeviceInfo;
	getProfiles(device);

	export let profile: Profile;
	export async function refresh() {
		await getProfiles(device);
	}
	// Settings > Scenes changes the list of profiles behind this component's back.
	const onProfilesChanged = () => {
		refresh();
		if (device?.id) invoke<string[]>("get_profile_order", { device: device.id }).then((order) => (profileOrder = order));
	};
	window.addEventListener("profiles-changed", onProfilesChanged);
	onDestroy(() => window.removeEventListener("profiles-changed", onProfilesChanged));
	export let sidebar: boolean = false;
	let switchSeq = 0;
	export async function setProfile(id: string) {
		if (!device || !id) return;
		if (value != id) {
			value = id;
			return;
		}
		const seq = ++switchSeq;
		await invoke("set_selected_profile", { device: device.id, id });
		const selected: Profile = await invoke("get_selected_profile", { device: device.id });
		if (seq != switchSeq) return;
		profile = selected;

		if (id.startsWith("__folder_")) return;
		let folder = id.includes("/") ? id.split("/")[0] : "";
		if (folders[folder]) {
			if (!folders[folder].includes(id)) folders[folder].push(id);
		} else folders[folder] = [id];
		folders = folders;

		$inspectedInstance = null;
	}

	listen("rerender_images", async () => {
		try {
			profile = await invoke("get_selected_profile", { device: device.id });
		} catch {}
	});

	async function deleteProfile(id: string) {
		for (const devices of Object.values(applicationProfiles)) {
			if (devices[device.id] == id) {
				delete devices[device.id];
				applicationProfiles = applicationProfiles;
			}
		}
		await invoke("delete_profile", { device: device.id, profile: id });
		let folder = id.includes("/") ? id.split("/")[0] : "";
		folders[folder].splice(folders[folder].indexOf(id), 1);
		folders = folders;
	}

	let renamingProfile: string | null = null;
	let renameInput: HTMLInputElement;
	let newId: string = "";

	async function saveRenamedProfile(oldId: string) {
		if (!renameInput.checkValidity() || !newId) return;
		if (newId == oldId) {
			renamingProfile = null;
			return;
		}

		// Check if a profile with the new ID already exists
		const allProfiles = Object.values(folders).flat();
		if (allProfiles.includes(newId)) {
			message($t("profile_manager.rename.exists", { id: newId }), { title: $t("profile_manager.rename.failed"), buttons: { ok: $t("dialog.ok") } });
			return;
		}
		const labelsBefore = sidebarEntries.map((e) => e.label);
		const oldLabel = sidebarEntries.find((e) => e.ids.includes(oldId))?.label;

		try {
			await invoke("rename_profile", { device: device.id, oldId, newId, retain: false });
			// The backend moved the selection to the new name when the active profile was renamed: follow it.
			if (value == oldId) await setProfile(newId);
		} catch (error: any) {
			message(error, { title: $t("profile_manager.rename.failed"), buttons: { ok: $t("dialog.ok") } });
			console.error(error);
		}

		// Update application profile mappings
		for (const devices of Object.values(applicationProfiles)) {
			if (devices[device.id] == oldId) devices[device.id] = newId;
		}
		applicationProfiles = applicationProfiles;

		// Update folders structure
		const oldFolder = oldId.includes("/") ? oldId.split("/")[0] : "";
		const newFolder = newId.includes("/") ? newId.split("/")[0] : "";

		// Remove from old folder
		if (folders[oldFolder]) {
			const index = folders[oldFolder].indexOf(oldId);
			if (index != -1) {
				folders[oldFolder].splice(index, 1);
				if (folders[oldFolder].length == 0 && oldFolder != "") delete folders[oldFolder];
			}
		}

		// Add to new folder
		if (folders[newFolder]) folders[newFolder].push(newId);
		else folders[newFolder] = [newId];

		folders = folders;
		renamingProfile = null;

		// Keep the profile where it was in the list.
		await tick();
		const newLabel = sidebarEntries.find((e) => e.ids.includes(newId))?.label;
		if (oldLabel && newLabel && oldLabel != newLabel && !sidebarEntries.some((e) => e.label == oldLabel)) {
			await saveOrder(labelsBefore.map((label) => (label == oldLabel ? newLabel : label)));
		}
	}
	$: if (renameInput) renameInput.focus();

	async function duplicateProfile(id: string) {
		let newId = id + $t("profile_manager.duplicate.suffix");

		// Check if a profile with the new ID already exists
		const allProfiles = Object.values(folders).flat();
		let counter = 1;
		while (allProfiles.includes(newId)) {
			counter++;
			newId = `${id}${$t("profile_manager.duplicate.suffix")} ${counter}`;
		}

		await invoke("rename_profile", { device: device.id, oldId: id, newId, retain: true });
		await getProfiles(device);
	}

	let oldValue: string;
	$: {
		if (value == "opendeck_edit_profiles") {
			if (oldValue) showPopup = true;
			value = oldValue;
		} else if (value && value != oldValue && (!profile || profile.id != value)) {
			setProfile(value);
			oldValue = value;
		}
	}

	let profileOrder: string[] = [];
	$: if (device?.id) invoke<string[]>("get_profile_order", { device: device.id }).then((order) => (profileOrder = order));

	// Sidebar: one entry per profile; profiles made only of "Page N" sub-profiles collapse into a single entry.
	const PAGE_ID = /^(.*)\/Page (\d+)$/;
	$: sidebarEntries = (() => {
		const entries: { label: string; target: string; active: boolean; ids: string[] }[] = [];
		for (const [folder, ids] of Object.entries(folders)) {
			if (folder && ids.length && ids.every((i) => PAGE_ID.test(i))) {
				const sorted = [...ids].sort((a, b) => parseInt(PAGE_ID.exec(a)![2]) - parseInt(PAGE_ID.exec(b)![2]));
				entries.push({ label: folder, target: sorted[0], active: !!value && ids.includes(value), ids });
			} else {
				for (const id of ids) entries.push({ label: folder ? id : id, target: id, active: id == value, ids: [id] });
			}
		}
		// Stream Dock's own order when the importer saved one; anything not in it (new profiles) goes last, alphabetically.
		const rank = (label: string) => {
			const index = profileOrder.indexOf(label);
			return index < 0 ? profileOrder.length : index;
		};
		return entries.sort((a, b) => rank(a.label) - rank(b.label) || a.label.localeCompare(b.label, undefined, { numeric: true }));
	})();

	// Creating only makes profiles. Pages are added and removed with the buttons under the keys.
	async function createProfile() {
		if (!nameInput.checkValidity() || !nameInput.value.trim()) return;
		const name = nameInput.value.trim();
		try {
			if (Object.values(folders).flat().some((id) => id == name || id.startsWith(`${name}/`))) {
				message($t("profile_manager.exists", { name }), { title: $t("profile_manager.create_failed"), kind: "error" });
				return;
			}
			await setProfile(name);
			await getProfiles(device);
			value = name;
		} catch (error: any) {
			message(error, { title: $t("profile_manager.create_failed"), kind: "error" });
			return;
		}
		nameInput.value = "";
		nameInput.focus();
	}

	// Adds a page to a profile from the list. A profile without pages first becomes "Name/Page 1" (what it already was, as its only page).
	async function addPageTo(entry: Entry, hasPages: boolean) {
		try {
			let next = 2;
			if (hasPages) {
				const numbers = entry.ids.map((id) => parseInt(PAGE_ID.exec(id)?.[2] ?? "0"));
				next = Math.max(...numbers) + 1;
			} else {
				await invoke("rename_profile", { device: device.id, oldId: entry.label, newId: `${entry.label}/Page 1`, retain: false });
			}
			const created = `${entry.label}/Page ${next}`;
			await getProfiles(device);
			const keep = value;
			await setProfile(created);
			// Only follow the new page when the profile was already on screen; otherwise the device stays where it was.
			if (!entry.active && keep) await setProfile(keep);
			await getProfiles(device);
		} catch (error: any) {
			message(error, { title: $t("profile_manager.add_page_failed"), kind: "error" });
		}
	}

	// A page is "Name/Page N": duplicating one adds a new last page with the same content, and deleting one closes the gap in the numbering.
	async function duplicatePage(entry: Entry, page: string) {
		try {
			const next = Math.max(...entry.ids.map((id) => parseInt(PAGE_ID.exec(id)?.[2] ?? "0"))) + 1;
			await invoke("rename_profile", { device: device.id, oldId: page, newId: `${entry.label}/Page ${next}`, retain: true });
			await getProfiles(device);
		} catch (error: any) {
			message(error, { title: $t("profile_manager.duplicate_page_failed"), kind: "error" });
		}
	}

	async function deletePageOf(entry: Entry, page: string) {
		if (entry.ids.length < 2) {
			message($t("profile_manager.last_page"), { title: $t("profile_manager.delete_page_failed"), kind: "warning" });
			return;
		}
		const number = parseInt(PAGE_ID.exec(page)?.[2] ?? "0");
		if (!(await ask($t("profile_manager.delete_page_question", { number, name: entry.label }), { title: $t("profile_manager.delete_page"), kind: "warning", okLabel: $t("dialog.yes"), cancelLabel: $t("dialog.no") }))) return;
		try {
			await deleteProfile(page);
			const remaining = pageRows(
				entry.ids.filter((id) => id != page),
				true,
			);
			// Lower numbers first: each page moves down into a name that is already free.
			for (const [index, id] of remaining.entries()) {
				const wanted = `${entry.label}/Page ${index + 1}`;
				if (id != wanted) await invoke("rename_profile", { device: device.id, oldId: id, newId: wanted, retain: false });
			}
		} catch (error: any) {
			message(error, { title: $t("profile_manager.delete_page_failed"), kind: "error" });
		}
		await getProfiles(device);
	}

	async function saveOrder(order: string[]) {
		profileOrder = order;
		await invoke("set_profile_order", { device: device.id, order });
	}

	// A profile with pages ("Name/Page 1", ...) is one entry in the list: these act on all its pages at once.
	let renamingFolder: string | null = null;
	let folderNewName = "";
	let folderInput: HTMLInputElement;
	$: if (folderInput) folderInput.focus();
	function pageRows(ids: string[], isFolder: boolean): string[] {
		if (!isFolder) return ids;
		const number = (id: string) => parseInt(PAGE_ID.exec(id)?.[2] ?? "0");
		return [...ids].sort((a, b) => number(a) - number(b));
	}
	type Entry = { label: string; target: string; active: boolean; ids: string[] };

	async function renameFolder(entry: Entry) {
		const name = folderNewName.trim();
		if (!folderInput?.checkValidity() || !name) return;
		if (name == entry.label) {
			renamingFolder = null;
			return;
		}
		if (sidebarEntries.some((e) => e.label == name)) {
			message($t("profile_manager.rename.exists", { id: name }), { title: $t("profile_manager.rename.failed"), buttons: { ok: $t("dialog.ok") } });
			return;
		}
		const before = sidebarEntries.map((e) => e.label);
		for (const id of entry.ids) {
			const page = PAGE_ID.exec(id)!;
			await invoke("rename_profile", { device: device.id, oldId: id, newId: `${name}/Page ${page[2]}`, retain: false });
			for (const devices of Object.values(applicationProfiles ?? {})) if (devices[device.id] == id) devices[device.id] = `${name}/Page ${page[2]}`;
		}
		renamingFolder = null;
		await saveOrder(before.map((label) => (label == entry.label ? name : label)));
		await getProfiles(device);
	}

	async function duplicateFolder(entry: Entry) {
		const suffix = $t("profile_manager.duplicate.suffix");
		let copy = entry.label + suffix;
		let counter = 1;
		while (sidebarEntries.some((e) => e.label == copy)) copy = `${entry.label}${suffix} ${++counter}`;
		const before = sidebarEntries.map((e) => e.label);
		for (const id of entry.ids) {
			const page = PAGE_ID.exec(id)!;
			await invoke("rename_profile", { device: device.id, oldId: id, newId: `${copy}/Page ${page[2]}`, retain: true });
		}
		before.splice(before.indexOf(entry.label) + 1, 0, copy);
		await saveOrder(before);
		await getProfiles(device);
	}

	async function deleteFolder(entry: Entry) {
		if (!(await ask($t("profile_manager.delete_profile_question", { name: entry.label }), { title: $t("profile_manager.delete_profile"), kind: "warning", okLabel: $t("dialog.yes"), cancelLabel: $t("dialog.no") }))) return;
		const before = sidebarEntries.map((e) => e.label).filter((label) => label != entry.label);
		for (const id of entry.ids) await deleteProfile(id);
		await saveOrder(before);
		await getProfiles(device);
	}

	// The pages of a profile are "Name/Page 1", "Name/Page 2", ...: moving a page renumbers them all, which is also what the page buttons show.
	let draggedPage = "";
	let pageDropTarget = "";
	async function dropPage(entry: Entry, target: string) {
		const from = draggedPage;
		draggedPage = "";
		pageDropTarget = "";
		const ids = pageRows(entry.ids, true);
		if (!from || from == target || !ids.includes(from) || !ids.includes(target)) return;
		const order = ids.filter((id) => id != from);
		order.splice(order.indexOf(target), 0, from);
		const moves = order.map((id, index) => ({ id, final: `${entry.label}/Page ${index + 1}` })).filter((move) => move.id != move.final);
		if (!moves.length) return;
		try {
			// Two steps through temporary names, so that a page never lands on a name that is still taken.
			for (const [i, move] of moves.entries()) await invoke("rename_profile", { device: device.id, oldId: move.id, newId: `${entry.label}/__moving ${i}`, retain: false });
			for (const [i, move] of moves.entries()) await invoke("rename_profile", { device: device.id, oldId: `${entry.label}/__moving ${i}`, newId: move.final, retain: false });
		} catch (error: any) {
			message(error, { title: $t("profile_manager.move_page_failed"), kind: "error" });
		}
		for (const devices of Object.values(applicationProfiles ?? {})) {
			const move = moves.find((m) => m.id == devices[device.id]);
			if (move) devices[device.id] = move.final;
		}
		applicationProfiles = applicationProfiles;
		await getProfiles(device);
	}

	// Reordering the list by drag and drop, saved for the device.
	let dragged = "";
	let dropTarget = "";
	async function dropEntry(target: string) {
		const from = dragged;
		dragged = "";
		dropTarget = "";
		if (!from || from == target) return;
		const order = sidebarEntries.map((e) => e.label).filter((label) => label != from);
		order.splice(order.indexOf(target), 0, from);
		profileOrder = order;
		await invoke("set_profile_order", { device: device.id, order });
	}

	// A scene is a profile with its pages: it can be saved to a file and brought back, here or on another device.
	let transferNotice = "";
	async function exportEntry() {
		const entry = sidebarEntries.find((e) => e.active);
		if (!entry) return;
		transferNotice = "";
		try {
			if (await invoke("export_scene", { device: device.id, scene: entry.label })) transferNotice = `"${entry.label}" exported.`;
		} catch (error) {
			transferNotice = $t("profile_manager.export_failed", { error });
		}
	}
	async function importEntry() {
		transferNotice = "";
		try {
			const name = (await invoke("import_scene", { device: device.id })) as string | null;
			if (!name) return;
			await invoke("set_profile_order", { device: device.id, order: [...sidebarEntries.map((e) => e.label), name] });
			profileOrder = [...sidebarEntries.map((e) => e.label), name];
			await getProfiles(device);
			transferNotice = `Imported as "${name}".`;
		} catch (error) {
			transferNotice = $t("profile_manager.import_failed", { error });
		}
	}

	async function deleteCurrentEntry() {
		const entry = sidebarEntries.find((e) => e.active);
		if (!entry || sidebarEntries.length < 2) return;
		const next = sidebarEntries.find((e) => !e.active)!.target;
		value = next;
		await new Promise((r) => setTimeout(r, 150));
		for (const id of entry.ids) await deleteProfile(id);
		await getProfiles(device);
	}

	let showPopup: boolean = false;
	let nameInput: HTMLInputElement;

	// Every application with a window open is offered at once, not only the ones that have been in front since this page opened.
	async function refreshOpenApplications() {
		try {
			const open: string[] = await invoke("get_open_applications");
			applications = [...new Set([...(applications ?? []), ...open])].sort((a, b) => a.localeCompare(b));
		} catch {}
	}
	const openAppsTimer = setInterval(() => {
		if (showApplicationManager) refreshOpenApplications();
	}, 3000);
	onDestroy(() => clearInterval(openAppsTimer));
	let popupTab: "profiles" | "applications" = "profiles";
	let showApplicationManager = false;
	// The automatic profile switching pauses while the application list is on screen.
	$: showApplicationManager = showPopup && popupTab == "applications";
	$: if (showApplicationManager) refreshOpenApplications();
	let applications: string[];
	let applicationProfiles: { [appName: string]: { [device: string]: string } };
	(async () => {
		applications = await invoke("get_applications");
		applicationProfiles = await invoke("get_application_profiles");
	})();
	listen("applications", ({ payload }: { payload: string[] }) => (applications = payload));
	$: invoke("set_application_manager_open", { open: showApplicationManager });
	onDestroy(() => invoke("set_application_manager_open", { open: false }));
	$: associations = Object.entries(applicationProfiles ?? {})
		.filter(([, devices]) => devices[device.id])
		.sort((a, b) => (a[0] == "opendeck_default" ? -1 : b[0] == "opendeck_default" ? 1 : a[0].localeCompare(b[0])));
	$: profileGroups = Object.entries(folders)
		.sort()
		.map(([label, ids]) => ({ label, ids: [...ids].sort() }));
	function removeAssociation(appName: string) {
		delete applicationProfiles[appName][device.id];
		applicationProfiles = applicationProfiles;
	}
	let applicationsAddAppName: string = "opendeck_select_application";
	let applicationsAddProfile: string = "opendeck_select_profile";
	$: {
		if (applicationsAddAppName != "opendeck_select_application" && applicationsAddProfile != "opendeck_select_profile") {
			applicationProfiles[applicationsAddAppName] ||= {};
			applicationProfiles[applicationsAddAppName][device.id] = applicationsAddProfile;
			applicationsAddAppName = "opendeck_select_application";
			applicationsAddProfile = "opendeck_select_profile";
		}
	}
	$: {
		if (applicationProfiles) {
			applicationProfiles = Object.fromEntries(
				Object.entries(applicationProfiles).filter(([_, devices]) => Object.values(devices).filter((v) => v).length != 0),
			);
			invoke("set_application_profiles", { value: applicationProfiles });
		}
	}

	let measure: HTMLSpanElement;
	let selectWidth = 0;
	$: if (value && measure) {
		measure.textContent = value.includes("/") ? value.split("/")[1] : value;
		selectWidth = measure.offsetWidth + 18;
	}
</script>

{#if sidebar}
	<div class="flex flex-col h-full min-h-0">
		<div class="grow overflow-y-auto py-1" role="radiogroup" aria-label={$t("profile_manager.label")}>
			{#each sidebarEntries as entry (entry.ids.join("|"))}
				<button
					class="flex flex-row items-center w-full px-3 py-2.5 space-x-2 text-left text-sm hover:bg-neutral-800 transition-colors border-t-2 {dropTarget == entry.label && dragged != entry.label ? 'border-blue-400' : 'border-transparent'}"
					draggable="true"
					on:dragstart={(event) => {
						dragged = entry.label;
						event.dataTransfer?.setData("text/plain", entry.label);
					}}
					on:dragover|preventDefault={() => (dropTarget = entry.label)}
					on:dragleave={() => (dropTarget = dropTarget == entry.label ? "" : dropTarget)}
					on:drop|preventDefault={() => dropEntry(entry.label)}
					on:dragend={() => ((dragged = ""), (dropTarget = ""))}
					class:text-white={entry.active}
					class:text-neutral-300={!entry.active}
					role="radio"
					aria-checked={entry.active}
					on:click={() => (value = entry.target)}
				>
					<span class="inline-block w-3 h-3 shrink-0 rounded-full border border-neutral-400" class:bg-red-500={entry.active} class:border-red-500={entry.active}></span>
					<span class="truncate">{entry.label}</span>
				</button>
			{/each}
		</div>
		<div class="px-3 py-2 border-t border-neutral-800!">
			<button
				class="flex flex-row items-center justify-center w-full py-1.5 space-x-2 text-sm text-neutral-300 bg-neutral-800 hover:bg-neutral-700 transition-colors border border-neutral-700 rounded-lg"
				on:click={() => (showPopup = true)}
				title={$t("profile_manager.edit")}
				aria-label={$t("profile_manager.edit")}
			>
				<Pencil size="18" />
				<span class="capitalize">{$t("profile_manager.profiles")}</span>
			</button>
		</div>
	</div>
{:else}
<div class="select-profile-wrapper">
	<span bind:this={measure} class="invisible fixed whitespace-pre pointer-events-none" aria-hidden="true"></span>
	<select bind:value style:width="{selectWidth}px" aria-label={$t("profile_manager.label")}>
		{#each Object.entries(folders).sort() as [id, profiles]}
			{#if id && profiles.length}
				<optgroup label={id}>
					{#each profiles.sort() as profile}
						<option value={profile}>{profile.split("/")[1]}</option>
					{/each}
				</optgroup>
			{:else}
				{#each profiles.sort() as profile}
					<option value={profile}>{profile}</option>
				{/each}
			{/if}
		{/each}
		<option value="opendeck_edit_profiles">{$t("profile_manager.edit")}</option>
	</select>
</div>
{/if}

<svelte:window
	on:keydown={(event) => {
		if (event.key == "Escape") {
			if (renamingProfile) renamingProfile = null;
			else showPopup = false;
		}
	}}
/>

<Popup show={showPopup} label="{device.name} {$t('profile_manager.profiles')}">
	<svelte:fragment slot="header">
		<button class="mr-1 float-right text-xl text-neutral-300" on:click={() => (showPopup = false)} aria-label={$t("settings.close")}>✕</button>
		<h2 class="text-xl font-semibold text-neutral-300">{device.name}</h2>
		<div class="flex flex-row mt-3 border-b border-neutral-700" role="tablist">
			<button
				role="tab"
				aria-selected={popupTab == "profiles"}
				class="px-4 py-2 text-sm rounded-t-lg {popupTab == "profiles" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}"
				on:click={() => (popupTab = "profiles")}>{$t("profile_manager.profiles_2")}</button
			>
			<button
				role="tab"
				aria-selected={popupTab == "applications"}
				class="px-4 py-2 text-sm rounded-t-lg {popupTab == "applications" ? "bg-neutral-700 text-white" : "text-neutral-400 hover:text-neutral-200"}"
				on:click={() => (popupTab = "applications")}>{$t("profile_manager.application_profiles")}</button
			>
		</div>
	</svelte:fragment>

	{#if popupTab == "profiles"}
	<div class="flex flex-col space-y-4 mt-3 text-neutral-300">
		<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
			<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("profile_manager.new_profile")}</div>
			<div class="flex flex-row items-center px-4 py-3 space-x-2">
				<input
					bind:this={nameInput}
					pattern="[a-zA-Z0-9_ ]+"
					class="grow px-3 py-1.5 text-neutral-300 invalid:text-red-400 bg-neutral-700 border border-neutral-600 rounded-lg"
					placeholder={$t("profile_manager.create.label")}
					aria-label={$t("profile_manager.create.label")}
					on:keydown={(event) => {
						if (event.key == "Enter") createProfile();
					}}
				/>
				<button
					on:click={createProfile}
					class="flex items-center px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors"
				>
					{$t("profile_manager.create")}
				</button>
			</div>
			<div class="px-4 py-2 text-xs text-neutral-500">{$t("profile_manager.pages_are_added_and_removed_with")}</div>
		</div>

		<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
			<div class="flex flex-row items-center px-4 py-2">
				<span class="grow text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("profile_manager.your_profiles")}</span>
				<button class="mr-2 flex items-center px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={importEntry} title={$t("profile_manager.import_a_profile_file")}><DownloadSimple size={18} class="mr-1" />{$t("profile_manager.import")}</button>
				<button class="flex items-center px-3 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={exportEntry} title={$t("profile_manager.export_the_selected_profile_to_a")}><UploadSimple size={18} class="mr-1" />{$t("profile_manager.export")}</button>
			</div>
			{#if transferNotice}<div class="px-4 py-2 text-sm text-neutral-300 bg-neutral-800/60">{transferNotice}</div>{/if}

			{#each sidebarEntries as entry (entry.ids.join("|"))}
				{@const isFolder = entry.ids.length > 0 && entry.ids.every((i) => PAGE_ID.test(i))}
				{@const rows = pageRows(entry.ids, isFolder)}
				<div
					class="flex flex-col {dropTarget == entry.label && dragged != entry.label ? 'shadow-[0_-2px_0_0_#60a5fa]' : ''}"
					role="group"
					on:dragover|preventDefault={() => {
						if (dragged) dropTarget = entry.label;
					}}
					on:dragleave={() => (dropTarget = dropTarget == entry.label ? "" : dropTarget)}
					on:drop|preventDefault={() => dropEntry(entry.label)}
				>
					{#if isFolder}
						<div class="flex flex-row items-center px-4 py-2 space-x-3 {entry.active ? 'bg-neutral-800' : ''}" role="presentation">
							<span
								class="cursor-grab text-neutral-500 select-none"
								role="presentation"
								title={$t("profile_manager.drag_to_reorder")}
								draggable="true"
								on:dragstart={(event) => {
									dragged = entry.label;
									event.dataTransfer?.setData("text/plain", entry.label);
								}}
								on:dragend={() => ((dragged = ""), (dropTarget = ""))}>≡</span
							>
							{#if renamingFolder == entry.label}
								<!-- prettier-ignore -->
								<input
									bind:this={folderInput}
									bind:value={folderNewName}
									pattern="[a-zA-Z0-9_ ]+"
									class="grow px-2 py-1 text-neutral-300 invalid:text-red-400 bg-neutral-700 border border-neutral-600 rounded-lg"
									placeholder={$t("profile_manager.create.label")}
									on:keydown={(e) => {
										if (e.key === "Enter") renameFolder(entry);
										if (e.key === "Escape") renamingFolder = null;
									}}
								/>
								<button class="p-1.5 text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => renameFolder(entry)} title={$t("profile_manager.save")} aria-label={$t("profile_manager.save")}><FloppyDisk size="20" class="text-green-500" /></button>
							{:else}
								<input
									type="radio"
									checked={entry.active}
									on:click={() => {
										if (!entry.active) value = entry.target;
									}}
									id={`profile-${encodeURIComponent(entry.label)}`}
									aria-label={entry.label}
								/>
								<label class="grow font-semibold cursor-pointer" for={`profile-${encodeURIComponent(entry.label)}`}>{entry.label}<span class="ml-2 text-xs font-normal text-neutral-500">{rows.length} {rows.length == 1 ? "page" : "pages"}</span></label>
								{#if entry.active}<span class="text-xs text-green-400">{$t("profile_manager.on_device")}</span>{/if}
								<button class="p-1.5 text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => duplicateFolder(entry)} title={$t("profile_manager.duplicate")} aria-label={$t("profile_manager.duplicate")}><Copy size="20" /></button>
								<button class="p-1.5 text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => ((renamingFolder = entry.label), (folderNewName = entry.label))} title={$t("profile_manager.rename")} aria-label={$t("profile_manager.rename")}><Pencil size="20" /></button>
								{#if !entry.active}
									<button class="p-1.5 text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => deleteFolder(entry)} title={$t("profile_manager.delete")} aria-label={$t("profile_manager.delete")}><Trash size="20" /></button>
								{:else}
									<span class="w-[32px]"></span>
								{/if}
							{/if}
						</div>
					{/if}
					{#each rows as profile}
						<div
							class="flex flex-row items-center px-4 py-2 space-x-3 {isFolder ? 'ml-8 pl-3 border-l border-neutral-700' : ''} {profile == value ? 'bg-neutral-800' : ''} {isFolder && pageDropTarget == profile && draggedPage != profile ? 'shadow-[0_-2px_0_0_#60a5fa]' : ''}"
							role="presentation"
							draggable="true"
							on:dragstart={(event) => {
								event.stopPropagation();
								if (isFolder) draggedPage = profile;
								else dragged = entry.label;
								event.dataTransfer?.setData("text/plain", profile);
							}}
							on:dragend={() => ((dragged = ""), (dropTarget = ""), (draggedPage = ""), (pageDropTarget = ""))}
							on:dragover={(event) => {
								if (isFolder && draggedPage) {
									event.preventDefault();
									event.stopPropagation();
									pageDropTarget = profile;
								}
							}}
							on:drop={(event) => {
								if (isFolder && draggedPage) {
									event.preventDefault();
									event.stopPropagation();
									dropPage(entry, profile);
								}
							}}
						>
							<span class="cursor-grab text-neutral-500 select-none" role="presentation" title={$t("profile_manager.drag_to_reorder")}>≡</span>
							<input
								type="radio"
								bind:group={value}
								value={profile}
								disabled={renamingProfile == profile}
								id={`profile-${encodeURIComponent(profile)}`}
								aria-label={isFolder ? profile.split("/")[1] : profile}
							/>
							{#if profile == renamingProfile}
								<!-- prettier-ignore -->
								<input
									bind:this={renameInput}
									bind:value={newId}
									pattern="[a-zA-Z0-9_ ]+"
									class="grow px-2 py-1 text-neutral-300 invalid:text-red-400 bg-neutral-700 border border-neutral-600 rounded-lg"
									placeholder={$t("profile_manager.create.label")}
									on:keydown={(e) => {
										if (e.key === "Enter") saveRenamedProfile(profile);
									}}
								/>
								<button class="p-1.5 text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => saveRenamedProfile(profile)} title={$t("profile_manager.save")} aria-label={$t("profile_manager.save")}>
									<FloppyDisk size="20" class="text-green-500" />
								</button>
							{:else}
								<label class="grow {isFolder ? 'text-neutral-400' : ''} cursor-pointer" for={`profile-${encodeURIComponent(profile)}`}>{isFolder ? profile.split("/")[1] : profile}</label>
								{#if profile == value && !isFolder}<span class="text-xs text-green-400">{$t("profile_manager.on_device")}</span>{/if}
								<button class="p-1.5 text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => (isFolder ? duplicatePage(entry, profile) : duplicateProfile(profile))} title={$t("profile_manager.duplicate")} aria-label={$t("profile_manager.duplicate")}><Copy size="20" /></button>
								{#if !isFolder}
									<button class="p-1.5 text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => (renamingProfile = newId = profile)} title={$t("profile_manager.rename")} aria-label={$t("profile_manager.rename")}><Pencil size="20" /></button>
								{:else}
									<span class="w-[32px]"></span>
								{/if}
								{#if profile != value}
									<button class="p-1.5 text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => (isFolder ? deletePageOf(entry, profile) : deleteProfile(profile))} title={$t("profile_manager.delete")} aria-label={$t("profile_manager.delete")}><Trash size="20" /></button>
								{:else}
									<span class="w-[32px]"></span>
								{/if}
							{/if}
						</div>
					{/each}
					<div class="px-4 py-1.5 {isFolder ? 'ml-8 pl-3 border-l border-neutral-700' : ''}">
						<button class="flex items-center text-sm text-neutral-400 hover:text-neutral-100 transition-colors" on:click={() => addPageTo(entry, isFolder)} title={$t("profile_manager.add_page_to", { name: entry.label })}>
							<span class="mr-1 text-base leading-none">＋</span>{$t("profile_manager.add_a_page")}
						</button>
					</div>
				</div>
			{/each}
		</div>
	</div>
	{:else}
	<div class="flex flex-col space-y-4 mt-2 text-neutral-300">
		<div class="px-4 py-3 text-sm text-neutral-400 bg-neutral-900 border border-neutral-700 rounded-xl">
			<p>{$t("profile_manager.application_profiles.hint.1")}</p>
			<p class="mt-1">{$t("profile_manager.application_profiles.hint.2")}</p>
		</div>

		<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
			<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("profile_manager.profile_used_for_each_application")}</div>
			{#each associations as [appName, devices] (appName)}
				<div class="flex flex-row items-center px-4 py-2 space-x-3">
					<span class="w-56 shrink-0 truncate" class:font-semibold={appName == "opendeck_default"} title={appName == "opendeck_default" ? $t("profile_manager.default_profile") : appName}>
						{appName == "opendeck_default" ? $t("profile_manager.default_profile") : appName}
					</span>
					<div class="select-wrapper grow">
						<select
							bind:value={applicationProfiles[appName][device.id]}
							class="w-full"
							aria-label={$t("profile_manager.application_profiles.aria", { name: appName == "opendeck_default" ? $t("profile_manager.default_profile") : appName })}
						>
							{#each profileGroups as group}
								{#if group.label && group.ids.length}
									<optgroup label={group.label}>
										{#each group.ids as profile}<option value={profile}>{profile.replace("/", " / ")}</option>{/each}
									</optgroup>
								{:else}
									{#each group.ids as profile}<option value={profile}>{profile}</option>{/each}
								{/if}
							{/each}
						</select>
					</div>
					<button
						class="p-1.5 text-neutral-400 hover:text-red-400 transition-colors"
						title={$t("profile_manager.remove_application")}
						aria-label={$t("profile_manager.remove_application")}
						on:click={() => removeAssociation(appName)}
					>
						<Trash size="20" />
					</button>
				</div>
			{:else}
				<div class="px-4 py-4 text-sm text-neutral-500">{$t("profile_manager.no_application_has_its_own_profile")}</div>
			{/each}
		</div>

		<div class="flex flex-col bg-neutral-900 border border-neutral-700 rounded-xl divide-y divide-neutral-800">
			<div class="px-4 py-2 text-xs font-semibold tracking-wide uppercase text-neutral-400">{$t("profile_manager.add_an_application")}</div>
			<div class="flex flex-row items-center px-4 py-3 space-x-3">
				<div class="select-wrapper w-56 shrink-0">
					<select bind:value={applicationsAddAppName} class="w-full" aria-label={$t("profile_manager.select_application")}>
						<option selected disabled value="opendeck_select_application">{$t("profile_manager.select_application.placeholder")}</option>
						{#if !applicationProfiles["opendeck_default"] || !applicationProfiles["opendeck_default"][device.id]}
							<option value="opendeck_default">{$t("profile_manager.default_profile")}</option>
							{#if (applications ?? []).filter((appName) => !applicationProfiles[appName] || !applicationProfiles[appName][device.id]).length > 0}
								<option disabled>──────────</option>
							{/if}
						{/if}
						{#each applications ?? [] as appName}
							{#if !applicationProfiles[appName] || !applicationProfiles[appName][device.id]}
								<option value={appName}>{appName}</option>
							{/if}
						{/each}
					</select>
				</div>
				<div class="select-wrapper grow">
					<select bind:value={applicationsAddProfile} class="w-full" aria-label={$t("profile_manager.select_profile")}>
						<option selected disabled value="opendeck_select_profile">{$t("profile_manager.select_profile.placeholder")}</option>
						{#each profileGroups as group}
							{#if group.label && group.ids.length}
								<optgroup label={group.label}>
									{#each group.ids as profile}<option value={profile}>{profile.replace("/", " / ")}</option>{/each}
								</optgroup>
							{:else}
								{#each group.ids as profile}<option value={profile}>{profile}</option>{/each}
							{/if}
						{/each}
					</select>
				</div>
			</div>
			<div class="px-4 py-2 text-xs text-neutral-500">{$t("profile_manager.the_list_shows_every_application_with")}</div>
		</div>
	</div>
	{/if}
</Popup>

