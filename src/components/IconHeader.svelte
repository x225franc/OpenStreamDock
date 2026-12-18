<script lang="ts">
	import type { ActionInstance } from "$lib/ActionInstance";

	import { renderImage, resizeImage } from "$lib/rendererHelper";

	import { invoke } from "@tauri-apps/api/core";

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
			instance.states[state].image_override = (await resizeImage(result)) ?? result;
			instance = instance;
			save();
		};
		reader.readAsDataURL(file);
		fileInput.value = "";
	}
</script>

<svelte:window on:click={close} on:keydown={(e) => e.key == "Escape" && close()} />

<div class="flex flex-row items-start px-6 py-3 space-x-4">
	<button class="relative w-16 h-16 shrink-0 rounded-xl overflow-visible" on:click={openMenu} aria-label="Icon">
		<canvas bind:this={canvas} class="w-16 h-16 rounded-xl" width="144" height="144"></canvas>
		<span class="absolute -top-1 -right-1 flex items-center justify-center w-5 h-5 text-[11px] bg-neutral-900 border border-neutral-500 rounded-full text-neutral-200">⚙</span>
	</button>
	<div class="flex flex-row items-center grow space-x-2 pt-2 text-sm text-neutral-300">
		<label for="ih-title" class="w-12 text-right">Title:</label>
		<input
			id="ih-title"
			class="grow px-2 py-1 bg-neutral-700 border border-neutral-600 rounded"
			placeholder={s.text}
			bind:value={instance.states[state].text_override}
			on:change={save}
		/>
		<button class="w-8 h-8 italic font-serif bg-neutral-700 border border-neutral-600 rounded" title="Font settings" on:click={onOpenEditor}>T</button>
	</div>
</div>

<input bind:this={fileInput} type="file" accept="image/*" class="hidden" on:change={onFile} />

{#if menu}
	<div class="fixed z-50 text-sm text-neutral-100" style="left:{menu.x}px;top:{menu.y}px" on:click|stopPropagation role="menu" tabindex="-1" on:keydown={() => {}}>
		<div class="w-48 py-1 bg-neutral-700 border border-neutral-600 shadow-lg">
			<div class="px-4 py-1.5 text-neutral-500">Icon</div>
			<button class="block w-full px-4 py-1.5 text-left hover:bg-blue-600" on:click={pickFile}>Select Local File</button>
			<button class="block w-full px-4 py-1.5 text-left text-neutral-500 cursor-not-allowed" disabled title="Not implemented yet">Open Icon Library</button>
			<button class="block w-full px-4 py-1.5 text-left text-neutral-500 cursor-not-allowed" disabled title="Not implemented yet">Screen Capture</button>
			<button class="flex w-full px-4 py-1.5 text-left hover:bg-blue-600 {showSub ? 'bg-blue-600' : ''}" on:mouseenter={() => (showSub = true)} on:click={() => (showSub = !showSub)}>
				<span class="grow">Screenshot settings</span><span>›</span>
			</button>
			<button class="block w-full px-4 py-1.5 text-left hover:bg-blue-600" on:mouseenter={() => (showSub = false)} on:click={reset}>Reset to default</button>
		</div>
		{#if showSub}
			<div class="absolute left-48 top-[72px] w-64 py-1 bg-neutral-700 border border-neutral-600 shadow-lg">
				<label class="flex justify-end items-center px-3 py-1 space-x-2">Proportional scaling: <input type="checkbox" bind:checked={proportional} /></label>
				<label class="flex justify-end items-center px-3 py-1 space-x-2">Rounded corner screenshot: <input type="checkbox" bind:checked={rounded} /></label>
				<label class="flex justify-end items-center px-3 py-1 space-x-2">Circular screenshot: <input type="checkbox" bind:checked={circular} /></label>
			</div>
		{/if}
	</div>
{/if}
