<script lang="ts">
	import { t } from "$lib/i18n";
	import type { ActionInstance } from "$lib/ActionInstance";

	import { renderImage, resizeImage } from "$lib/rendererHelper";

	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";
	import { onDestroy, onMount } from "svelte";

	export let instance: ActionInstance;
	export let onOpenEditor: () => void;

	let state = 0;
	let canvas: HTMLCanvasElement;
	let fileInput: HTMLInputElement;
	let menu: { x: number; y: number } | null = null;
	let showSub = false;
	let proportional = false;
	let rounded = false;
	let circular = false;

	$: s = instance.states[state];
	// Saved instances keep an old copy of their action, so ask the current catalogue whether this action takes a user title.
	let titleDisabledUuids = new Set<string>();
	onMount(async () => {
		const categories: { [name: string]: { actions: { uuid: string; user_title_enabled?: boolean }[] } } = await invoke("get_categories");
		titleDisabledUuids = new Set(
			Object.values(categories)
				.flatMap((category) => category.actions)
				.filter((action) => action.user_title_enabled === false)
				.map((action) => action.uuid),
		);
	});
	$: titleEnabled = instance.action.user_title_enabled !== false && !titleDisabledUuids.has(instance.action.uuid);
	$: renderImage(canvas, null, s, instance.action.states[state]?.image ?? instance.action.icon, false, false, true, false, false, 0);
	function save() {
		invoke("set_state", { context: instance.context, index: state, state: instance.states[state] });
	}
	function openMenu(event: MouseEvent) {
		event.preventDefault();
		event.stopPropagation();
		const r = (event.currentTarget as HTMLElement).getBoundingClientRect();
		menu = { x: r.left + r.width - 8, y: r.top + 24 };
		showSub = false;
	}
	function close() {
		menu = null;
		showSub = false;
	}
	function pickFile() {
		close();
		fileInput.click();
	}
	// What the plugin draws on the key (a clock, a temperature) changes all the time: the preview has to follow the key, not stay on
	// the picture that was current when the key was selected.
	let unlistenState: (() => void) | undefined;
	onMount(async () => {
		unlistenState = await listen<{ context: string; contents: ActionInstance | null }>("update_state", ({ payload }) => {
			if (!payload.contents || payload.context != instance.context) return;
			instance.states = payload.contents.states;
			instance.current_state = payload.contents.current_state;
			instance = instance;
		});
	});
	let unlisten: (() => void) | undefined;
	onMount(async () => {
		unlisten = await listen<string | null>("capture_done", async ({ payload }) => {
			if (!payload) return;
			const image = await shapeCapture(payload);
			instance.states[state].image_override = image;
			instance = instance;
			save();
		});
	});
	onDestroy(() => {
		unlisten?.();
		unlistenState?.();
	});

	async function startCapture() {
		close();
		await invoke("start_screen_capture");
	}

	function shapeCapture(source: string): Promise<string> {
		return new Promise((resolve) => {
			const picture = new Image();
			picture.onload = () => {
				const size = 144;
				const out = document.createElement("canvas");
				out.width = out.height = size;
				const ctx = out.getContext("2d")!;
				ctx.save();
				ctx.beginPath();
				if (circular) ctx.arc(size / 2, size / 2, size / 2, 0, Math.PI * 2);
				else if (rounded) ctx.roundRect(0, 0, size, size, 28);
				else ctx.rect(0, 0, size, size);
				ctx.clip();
				if (proportional) {
					const k = Math.min(size / picture.width, size / picture.height);
					const w = picture.width * k;
					const h = picture.height * k;
					ctx.drawImage(picture, (size - w) / 2, (size - h) / 2, w, h);
				} else {
					ctx.drawImage(picture, 0, 0, size, size);
				}
				ctx.restore();
				resolve(out.toDataURL("image/png"));
			};
			picture.src = source;
		});
	}

	function reset() {
		close();
		instance.states[state].image_override = null;
		instance = instance;
		save();
	}
	function onFile() {
		const file = fileInput.files?.[0];
		if (!file) return;
		const reader = new FileReader();
		reader.onload = async () => {
			const result = reader.result?.toString();
			if (!result) return;
			// An animated GIF keeps its frames (the key decodes and plays it); a very large one stays a still image.
			if (file.type == "image/gif" && result.length < 4_000_000) instance.states[state].image_override = result;
			else instance.states[state].image_override = (await resizeImage(result)) ?? result;
			instance = instance;
			save();
		};
		reader.readAsDataURL(file);
		fileInput.value = "";
	}
</script>

<svelte:window on:click={close} on:keydown={(e) => e.key == "Escape" && close()} />

<div class="flex flex-row items-start px-6 py-3 space-x-4">
	<button class="relative w-16 h-16 shrink-0 rounded-xl overflow-visible" on:click={openMenu} aria-label={$t("icon_header.icon")}>
		<canvas bind:this={canvas} class="w-16 h-16 rounded-xl" width="144" height="144"></canvas>
		<span class="absolute -top-1 -right-1 flex items-center justify-center w-5 h-5 text-[11px] bg-neutral-900 border border-neutral-500 rounded-full text-neutral-200">⚙</span>
	</button>
	<div class="flex flex-row items-center grow space-x-2 pt-2 text-sm text-neutral-300">
		<label for="ih-title" class="w-12 text-right">{$t("icon_header.title")}</label>
		<input
			id="ih-title"
			class="grow px-2 py-1 bg-neutral-700 border border-neutral-600 rounded"
			class:opacity-60={!titleEnabled}
			disabled={!titleEnabled}
			placeholder={titleEnabled ? s.text : "Disabled"}
			value={titleEnabled ? (instance.states[state].text_override ?? "") : "Disabled"}
			on:input={(event) => {
				if (titleEnabled) instance.states[state].text_override = event.currentTarget.value;
			}}
			on:change={save}
		/>
		<button class="w-8 h-8 italic font-serif bg-neutral-700 border border-neutral-600 rounded" title={$t("icon_header.font_settings")} disabled={!titleEnabled} class:opacity-40={!titleEnabled} on:click={onOpenEditor}>T</button>
	</div>
</div>

<input bind:this={fileInput} type="file" accept="image/*" class="hidden" on:change={onFile} />

{#if menu}
	<div class="fixed z-50 text-sm text-neutral-100" style="left:{menu.x}px;top:{menu.y}px" on:click|stopPropagation role="menu" tabindex="-1" on:keydown={() => {}}>
		<div class="w-48 py-1 bg-neutral-700 border border-neutral-600 shadow-lg">
			<div class="px-4 py-1.5 text-neutral-500">{$t("icon_header.icon")}</div>
			<button class="block w-full px-4 py-1.5 text-left hover:bg-blue-600" on:click={pickFile}>{$t("icon_header.select_local_file")}</button>
			<button class="block w-full px-4 py-1.5 text-left hover:bg-blue-600" on:click={startCapture}>{$t("icon_header.screen_capture")}</button>
			<button class="flex w-full px-4 py-1.5 text-left hover:bg-blue-600 {showSub ? 'bg-blue-600' : ''}" on:mouseenter={() => (showSub = true)} on:click={() => (showSub = !showSub)}>
				<span class="grow">{$t("icon_header.screenshot_settings")}</span><span>›</span>
			</button>
			<button class="block w-full px-4 py-1.5 text-left hover:bg-blue-600" on:mouseenter={() => (showSub = false)} on:click={reset}>{$t("icon_header.reset_to_default")}</button>
		</div>
		{#if showSub}
			<div class="absolute left-48 top-[54px] w-64 py-1 bg-neutral-700 border border-neutral-600 shadow-lg">
				<label class="flex justify-end items-center px-3 py-1 space-x-2">{$t("icon_header.proportional_scaling")} <input type="checkbox" bind:checked={proportional} /></label>
				<label class="flex justify-end items-center px-3 py-1 space-x-2">{$t("icon_header.rounded_corner_screenshot")} <input type="checkbox" bind:checked={rounded} /></label>
				<label class="flex justify-end items-center px-3 py-1 space-x-2">{$t("icon_header.circular_screenshot")} <input type="checkbox" bind:checked={circular} /></label>
			</div>
		{/if}
	</div>
{/if}
