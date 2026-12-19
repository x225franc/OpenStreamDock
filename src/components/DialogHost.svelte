<script lang="ts">
	import Info from "phosphor-svelte/lib/Info";
	import Warning from "phosphor-svelte/lib/Warning";
	import WarningCircle from "phosphor-svelte/lib/WarningCircle";

	import { answerDialog, dialogs, message } from "$lib/dialog";
	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";
	import { onDestroy, onMount, tick } from "svelte";

	// Messages from the backend (installed, updated, new version available) are shown in the same box.
	async function takePending() {
		const pending = await invoke<{ title: string; text: string; kind: "info" | "warning" | "error" }[]>("take_pending_dialogs");
		for (const item of pending) message(item.text, { title: item.title, kind: item.kind });
	}
	let unlisten: (() => void) | undefined;
	onMount(async () => {
		unlisten = await listen("app-dialog", takePending);
		await takePending();
	});
	onDestroy(() => unlisten?.());

	// Only the oldest box is shown: the next one appears once it has been answered.
	$: current = $dialogs[0];
	let box: HTMLDivElement | undefined;
	$: if (current) tick().then(() => box?.focus());

	function onkeydown(event: KeyboardEvent) {
		if (!current) return;
		if (event.key == "Escape") {
			event.preventDefault();
			event.stopPropagation();
			answerDialog(current.id, false);
		} else if (event.key == "Enter") {
			event.preventDefault();
			event.stopPropagation();
			answerDialog(current.id, true);
		}
	}
</script>

<svelte:window on:keydown|capture={onkeydown} />

{#if current}
	<div class="fixed inset-0 z-[100] flex items-center justify-center p-6 bg-black/60" role="presentation">
		<div
			bind:this={box}
			class="flex flex-col w-full max-w-md p-5 space-y-4 text-neutral-300 bg-neutral-800 border border-neutral-600 rounded-xl shadow-2xl outline-none"
			role="alertdialog"
			aria-modal="true"
			aria-label={current.title || current.text}
			tabindex="-1"
		>
			<div class="flex flex-row items-start space-x-3">
				<span class="mt-0.5 shrink-0 {current.kind == 'error' ? 'text-red-400' : current.kind == 'warning' ? 'text-amber-400' : 'text-blue-400'}">
					{#if current.kind == "error"}<WarningCircle size="28" />{:else if current.kind == "warning"}<Warning size="28" />{:else}<Info size="28" />{/if}
				</span>
				<div class="flex flex-col min-w-0">
					{#if current.title}<h2 class="text-lg font-semibold text-neutral-100">{current.title}</h2>{/if}
					<p class="mt-1 text-sm whitespace-pre-wrap break-words">{current.text}</p>
				</div>
			</div>
			<div class="flex flex-row justify-end space-x-2">
				{#if current.cancelLabel}
					<button class="px-4 py-1.5 text-sm text-neutral-200 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg transition-colors" on:click={() => answerDialog(current.id, false)}>{current.cancelLabel}</button>
				{/if}
				<button
					class="px-4 py-1.5 text-sm text-white border rounded-lg transition-colors {current.kind == 'warning' || current.kind == 'error' ? 'bg-red-700 hover:bg-red-600 border-red-600' : 'bg-blue-700 hover:bg-blue-600 border-blue-600'}"
					on:click={() => answerDialog(current.id, true)}>{current.okLabel}</button
				>
			</div>
		</div>
	</div>
{/if}
