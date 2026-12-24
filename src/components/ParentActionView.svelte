<script lang="ts">
	import type { Action } from "$lib/Action";
	import type { ActionInstance } from "$lib/ActionInstance";
	import type { Profile } from "$lib/Profile";

	import Trash from "phosphor-svelte/lib/Trash";
	import Key from "./Key.svelte";

	import { t } from "$lib/i18n";
	import { copiedItem, inspectedInstance, inspectedParentAction, knobChildLabels } from "$lib/propertyInspector";

	import { invoke } from "@tauri-apps/api/core";
	import { onMount, tick } from "svelte";

	export let profile: Profile;

	let listEl: HTMLDivElement;
	onMount(() => {
		const first = listEl?.querySelector("[role='listitem']") as HTMLElement | null;
		first?.focus();
	});

	// The parent can sit on a key or on a knob.
	$: slots = $inspectedParentAction!.controller == "Encoder" ? profile.sliders : profile.keys;
	function setSlot(value: ActionInstance) {
		if ($inspectedParentAction!.controller == "Encoder") profile.sliders[$inspectedParentAction!.position] = value;
		else profile.keys[$inspectedParentAction!.position] = value;
	}
	$: knobLabels = knobChildLabels(parentUuid);
	$: parentTitle = knobLabels.length ? slots[$inspectedParentAction!.position]!.action.name : cycleTitle(parentUuid);
	$: knobHint =
		parentUuid == "com.hotspot.streamdock.multiactions.ActionTrigger"
			? $t("parent_action_view.hint_trigger")
			: parentUuid == "com.hotspot.streamdock.multiactions.ActionWheel"
				? $t("parent_action_view.hint_wheel")
				: $t("parent_action_view.hint_group");
	let children: ActionInstance[];
	$: children = slots[$inspectedParentAction!.position]!.children!;
	let parentUuid: string;
	$: parentUuid = slots[$inspectedParentAction!.position]!.action.uuid;
	let parentContext: string;
	$: parentContext = slots[$inspectedParentAction!.position]!.context;
	let parentSettings: any;
	$: parentSettings = slots[$inspectedParentAction!.position]!.settings;

	function handleDragOver(event: DragEvent) {
		event.preventDefault();
		if (event.dataTransfer?.types.includes("action")) event.dataTransfer.dropEffect = "copy";
	}

	const LUNBO = "com.hotspot.streamdock.multiactions.LunBo";
	const RANDOM = "com.hotspot.streamdock.multiactions.random";
	/** Toggle, LunBo and Random: the children take turns instead of all running. */
	function isCycleParent(uuid: string | undefined): boolean {
		return uuid == "opendeck.toggleaction" || uuid == LUNBO || uuid == RANDOM;
	}
	function cycleTitle(uuid: string | undefined): string {
		if (uuid == LUNBO) return $t("parent_action_view.lunbo");
		if (uuid == RANDOM) return $t("parent_action_view.random");
		return uuid == "opendeck.toggleaction" ? $t("parent_action_view.toggle") : $t("parent_action_view.multi");
	}

	async function addAction(action: Action) {
		if (
			(parentUuid == "opendeck.multiaction" && !action.supported_in_multi_actions) ||
			(isCycleParent(parentUuid) && (action.uuid == "opendeck.multiaction" || isCycleParent(action.uuid)))
		) {
			return;
		}
		let response: ActionInstance | null = await invoke("create_instance", { context: $inspectedParentAction, action });
		if (response) setSlot(response);
	}

	async function handleDrop({ dataTransfer }: DragEvent) {
		if (dataTransfer?.getData("action")) {
			let action = JSON.parse(dataTransfer?.getData("action"));
			await addAction(action);
		}
	}

	async function handlePaste() {
		if (!$copiedItem || $copiedItem.type != "action") return;
		await addAction($copiedItem.action);
	}

	async function removeInstance(index: number, refocus = false) {
		await invoke("remove_instance", { context: children[index].context });
		children.splice(index, 1);
		slots[$inspectedParentAction!.position]!.children = children;

		if (index == 0) {
			slots[$inspectedParentAction!.position]!.settings.delays?.splice(0, 1);
		} else {
			slots[$inspectedParentAction!.position]!.settings.delays?.splice(index - 1, 1);
		}

		if (!refocus) return;

		await tick();
		const items = Array.from(listEl?.querySelectorAll("[role='listitem']") ?? []) as HTMLElement[];
		if (items.length == 0) return;

		const targetIndex = children.length == 0 ? 0 : Math.min(index, children.length - 1);
		for (let i = 0; i < items.length; i++) {
			items[i].tabIndex = i == targetIndex ? 0 : -1;
		}
		items[targetIndex]?.focus();
	}

	async function setDelay(index: number, event: Event) {
		const target = event.currentTarget as HTMLInputElement;
		const val = Math.max(0, parseInt(target.value) || 0);
		const settings = await invoke<any>("set_child_delay", { parentContext, index, delayMs: val });
		slots[$inspectedParentAction!.position]!.settings = settings;
	}

	async function setParentSetting(key: string, value: any) {
		const settings = await invoke<any>("set_parent_setting", { parentContext, key, value });
		if (settings) slots[$inspectedParentAction!.position]!.settings = settings;
	}

	function handleListKeydown(event: KeyboardEvent) {
		if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
		const list = event.currentTarget as HTMLElement;
		const items = Array.from(list.querySelectorAll("[role='listitem']"));
		const currentIndex = items.indexOf(document.activeElement?.closest("[role='listitem']") as Element);
		if (currentIndex == -1) return;

		event.preventDefault();

		let newIndex = currentIndex;
		switch (event.key) {
			case "ArrowDown":
				newIndex = Math.min(currentIndex + 1, items.length - 1);
				break;
			case "ArrowUp":
				newIndex = Math.max(currentIndex - 1, 0);
				break;
			case "Home":
				newIndex = 0;
				break;
			case "End":
				newIndex = items.length - 1;
				break;
		}

		if (newIndex == currentIndex) return;
		(items[currentIndex] as HTMLElement).tabIndex = -1;
		(items[newIndex] as HTMLElement).tabIndex = 0;
		(items[newIndex] as HTMLElement).focus();
	}
</script>

<svelte:window
	on:keydown={(event) => {
		if (event.key == "Escape") $inspectedParentAction = null;
	}}
/>

<div class="px-6 pt-6 pb-4 text-neutral-300">
	<button class="float-right text-xl" on:click={() => ($inspectedParentAction = null)} aria-label={$t("settings.close")}>✕</button>
	<h1 class="font-semibold text-2xl">{parentTitle}</h1>
	{#if knobLabels.length}<p class="mt-1 text-sm text-neutral-400">{knobHint}</p>{/if}
	{#if parentUuid == "opendeck.multiaction"}
		<!-- Stream Dock's cycle options (multiactionCycle*): repeat the steps, how many times, and the wait between two cycles. -->
		<div class="mt-3 flex flex-row flex-wrap items-center gap-x-5 gap-y-2 px-3 py-2 text-sm bg-neutral-800 border border-neutral-600 rounded-lg">
			<label class="flex items-center gap-2">
				<input type="checkbox" checked={parentSettings?.cycle === true} on:change={(e) => setParentSetting("cycle", e.currentTarget.checked)} />
				{$t("parent_action_view.open_loop")}
			</label>
			{#if parentSettings?.cycle === true}
				<label class="flex items-center gap-2">
					{$t("parent_action_view.number_of_cycles")}
					<input
						type="number"
						min="0"
						max="9999"
						value={parentSettings?.cycleNumber ?? 0}
						on:change={(e) => setParentSetting("cycleNumber", Math.max(0, parseInt(e.currentTarget.value) || 0))}
						class="no-spinner w-16 px-1 py-0.5 text-center bg-neutral-900 border border-neutral-600 rounded"
					/>
				</label>
				<label class="flex items-center gap-2">
					{$t("parent_action_view.loop_delay")}
					<input
						type="number"
						min="0"
						max="300000"
						step="100"
						value={parentSettings?.cycleDelay ?? 500}
						on:change={(e) => setParentSetting("cycleDelay", Math.max(0, parseInt(e.currentTarget.value) || 0))}
						class="no-spinner w-20 px-1 py-0.5 text-center bg-neutral-900 border border-neutral-600 rounded"
					/>
					<span class="text-neutral-500">ms</span>
				</label>
				<span class="text-xs text-neutral-500">{$t("parent_action_view.0_cycles_until_the_key_is")}</span>
			{/if}
		</div>
	{:else if parentUuid == LUNBO}
		<!-- Stream Dock's `StepTime`: how long each picture stays before the next one (1500 ms by default). -->
		<div class="mt-3 flex flex-row flex-wrap items-center gap-x-5 gap-y-2 px-3 py-2 text-sm bg-neutral-800 border border-neutral-600 rounded-lg">
			<label class="flex items-center gap-2">
				{$t("parent_action_view.step_time")}
				<input
					type="number"
					min="200"
					max="600000"
					step="100"
					value={parentSettings?.StepTime ?? 1500}
					on:change={(e) => setParentSetting("StepTime", Math.max(200, parseInt(e.currentTarget.value) || 1500))}
					class="no-spinner w-20 px-1 py-0.5 text-center bg-neutral-900 border border-neutral-600 rounded"
				/>
				<span class="text-neutral-500">ms</span>
			</label>
		</div>
	{/if}
</div>

<!-- svelte-ignore a11y-no-noninteractive-element-interactions -->
<div
	bind:this={listEl}
	class="flex flex-col h-128 overflow-auto"
	on:click={() => ($inspectedInstance = null)}
	role="list"
	aria-label="{cycleTitle(parentUuid)} {$t('parent_action_view.children')}"
	on:keydown={handleListKeydown}
>
	{#each children as instance, index}
		<!-- svelte-ignore a11y-no-noninteractive-tabindex a11y-no-noninteractive-element-interactions -->
		<div
			class="flex flex-row items-center mx-4 my-1 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-neutral-600 rounded-lg focus-within:outline-solid focus-within:outline-offset-2 focus-within:outline-blue-500"
			class:my-2={isCycleParent(parentUuid)}
			on:click|stopPropagation={() => ($inspectedInstance = instance.context)}
			on:focus|stopPropagation={() => ($inspectedInstance = instance.context)}
			on:keydown={(e) => {
				if (e.key == "Delete") removeInstance(index, true);
			}}
			role="listitem"
			tabindex={index == 0 ? 0 : -1}
		>
			<Key
				inslot={instance}
				context={null}
				active={false}
				scale={3 / 4}
				role="presentation"
				tabindex={-1}
				label={cycleTitle(parentUuid) +
					" " +
					$t("parent_action_view.child") +
					" " +
					(index + 1)}
			/>
			<p class="ml-4 text-xl text-neutral-300">{#if knobLabels.length}<span class="mr-3 text-sm text-neutral-400">{knobLabels[index] ?? `Action ${index + 1}`}</span>{/if}{instance.action.name}</p>
			<button
				class="ml-auto mr-10"
				on:click|stopPropagation={() => removeInstance(index)}
				tabindex={-1}
				aria-label={$t("parent_action_view.remove", { name: instance.action.name })}
			>
				<Trash size="32" class="text-neutral-400" />
			</button>
		</div>

		{#if parentUuid == "opendeck.multiaction" && index < children.length - 1}
			<div class="flex flex-row items-center gap-2 mx-14 my-1 px-3 py-2 bg-neutral-800 border border-dashed border-neutral-600 rounded-lg">
				<span class="text-xs text-neutral-400">{$t("parent_action_view.delay.label")}</span>
				<input
					type="number"
					min="0"
					max="300000"
					step="100"
					value={parentSettings?.delays?.[index] ?? 100}
					on:input={(e) => setDelay(index, e)}
					class="no-spinner w-20 px-1 py-0.5 text-center text-sm text-neutral-300 bg-neutral-900 border border-neutral-600 rounded"
					aria-label={$t("parent_action_view.delay.aria", { name: children[index + 1].action.name })}
				/>
				<span class="text-xs text-neutral-500">ms</span>
			</div>
		{/if}
	{/each}
	<!-- svelte-ignore a11y-no-noninteractive-tabindex a11y-no-noninteractive-element-interactions -->
	<div
		class="flex flex-row items-center mx-4 mt-2 mb-4 p-3 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-dashed border-neutral-600 rounded-lg focus-within:outline-solid focus-within:outline-offset-2 focus-within:outline-blue-500"
		on:dragover={handleDragOver}
		on:drop={handleDrop}
		on:click={() => ($inspectedInstance = null)}
		on:focus={() => ($inspectedInstance = null)}
		on:keydown={(e) => {
			if ((e.ctrlKey || e.metaKey) && e.key == "v") handlePaste();
		}}
		role="listitem"
		tabindex={children.length == 0 ? 0 : -1}
		aria-label={$t("parent_action_view.drag_copy")}
	>
		<img src="/cube.png" class="m-2 w-24 rounded-xl" alt="" />
		<p class="ml-4 text-xl text-neutral-400">{$t("parent_action_view.drag_paste")}</p>
	</div>
</div>

<style>
	:global(.no-spinner::-webkit-outer-spin-button),
	:global(.no-spinner::-webkit-inner-spin-button) {
		-webkit-appearance: none;
		margin: 0;
	}
	:global(.no-spinner[type="number"]) {
		-moz-appearance: textfield;
		appearance: textfield;
	}
</style>
