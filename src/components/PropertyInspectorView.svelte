<script lang="ts">
	import type { ActionInstance } from "$lib/ActionInstance";
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";

	import { t } from "$lib/i18n";
	import { getWebserverUrl, getWebSocketPort } from "$lib/ports";
	import { inspectedInstance } from "$lib/propertyInspector";

	import IconHeader from "./IconHeader.svelte";
	import SceneShiftSettings from "./SceneShiftSettings.svelte";
	import PageSettings from "./PageSettings.svelte";
	import InstanceEditor from "./InstanceEditor.svelte";
	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";

	// Which group (OpenStreamDock, Toolbox, Operation Flow...) each action comes from, shown above its settings.
	let groupOf: { [uuid: string]: string } = {};
	async function loadGroups() {
		try {
			const categories: { [name: string]: { actions: { uuid: string }[] } } = await invoke("get_categories");
			const map: { [uuid: string]: string } = {};
			for (const [name, category] of Object.entries(categories)) for (const action of category.actions) map[action.uuid] = name;
			groupOf = map;
		} catch {}
	}
	loadGroups();

	// Height of the settings pane. The default (auto) is the minimum; dragging the handle above it can only make it taller.
	const MIN_HEIGHT = 256;
	let customHeight: number | null = Number(localStorage.getItem("inspectorHeight")) || null;
	let resizing = false;

	function startResize(event: PointerEvent) {
		const handle = event.currentTarget as HTMLElement;
		const pane = handle.parentElement as HTMLElement;
		const startY = event.clientY;
		const startHeight = pane.getBoundingClientRect().height;
		resizing = true;
		handle.setPointerCapture(event.pointerId);
		const move = (e: PointerEvent) => {
			const max = Math.max(MIN_HEIGHT, window.innerHeight - 330);
			customHeight = Math.min(max, Math.max(MIN_HEIGHT, startHeight + (startY - e.clientY)));
		};
		const stop = () => {
			resizing = false;
			handle.removeEventListener("pointermove", move);
			handle.removeEventListener("pointerup", stop);
			handle.removeEventListener("pointercancel", stop);
			if (customHeight) localStorage.setItem("inspectorHeight", String(Math.round(customHeight)));
		};
		handle.addEventListener("pointermove", move);
		handle.addEventListener("pointerup", stop);
		handle.addEventListener("pointercancel", stop);
	}
	function resetHeight() {
		customHeight = null;
		localStorage.removeItem("inspectorHeight");
	}

	let showIconEditor = false;
	let iframes: { [context: string]: HTMLIFrameElement } = {};
	let iframeContainer: HTMLDivElement;
	let iframeClosePopup: HTMLButtonElement;
	let iframePopupsOpen: string[] = [];

	export let device: DeviceInfo;
	export let profile: Profile;

	async function iframeOnLoad(event: Event, instance: ActionInstance) {
		const iframe = iframes[instance.context] ?? event.target;
		const split = instance.context.split(".");

		const position = parseInt(split[3]);
		let coordinates: { row: number; column: number };
		if (split[2] == "Encoder") {
			coordinates = { row: 0, column: position };
		} else {
			coordinates = { row: Math.floor(position / device.columns), column: position % device.columns };
		}

		if (instance == null || !iframe?.src || !iframe.src.startsWith(getWebserverUrl())) return;
		const info = JSON.stringify(await invoke("make_info", { plugin: instance.action.plugin }));

		iframe?.contentWindow?.postMessage(
			{
				event: "connect",
				payload: [
					getWebSocketPort(),
					instance.context,
					"registerPropertyInspector",
					info,
					JSON.stringify({
						action: instance.action.uuid,
						context: instance.context,
						device: split[0],
						payload: {
							settings: instance.settings,
							coordinates,
							controller: split[2],
							state: instance.current_state,
							isInMultiAction: parseInt(split[4]) != 0,
						},
					}),
				],
			},
			getWebserverUrl(),
		);
	}

	const closePopup = (context: string) => {
		const iframe = iframes[context];
		if (iframe) {
			iframe.style.position = "";
			iframe.style.left = "";
			iframe.style.top = "";
			iframe.style.width = "100%";
			iframe.style.height = "100%";
			iframe.style.display = $inspectedInstance == context ? "block" : "none";
			iframe.contentWindow?.postMessage({ event: "windowClosed" }, getWebserverUrl());
		}

		iframePopupsOpen = iframePopupsOpen.filter((e) => e != context);

		if (iframePopupsOpen.length == 0) {
			iframeContainer.style.position = "";
			iframeContainer.style.width = "";
			iframeContainer.style.height = "";
			iframeContainer.style.padding = "";
			iframeContainer.style.zIndex = "0";
			iframeContainer.style.maxHeight = "";

			iframeClosePopup.style.display = "none";
		}
	};

	window.addEventListener("message", ({ data }) => {
		if (data.event == "windowOpened") {
			const iframe = iframes[data.payload];
			iframe.style.position = "absolute";
			iframe.style.left = "36px";
			iframe.style.top = "36px";
			iframe.style.width = "calc(100% - 72px)";
			iframe.style.height = "calc(100% - 72px)";
			iframe.style.display = "block";

			iframePopupsOpen.push(data.payload);

			iframeContainer.style.position = "absolute";
			iframeContainer.style.width = "100%";
			iframeContainer.style.height = "100%";
			iframeContainer.style.padding = "36px";
			iframeContainer.style.zIndex = "20";
			iframeContainer.style.maxHeight = "100vh";

			iframeClosePopup.style.display = "block";
		} else if (data.event == "windowClosed") {
			closePopup(data.payload);
		} else if (data.event == "openUrl") {
			invoke("open_url", { url: data.payload });
		} else if (data.event == "fetch") {
			function combineUint8Arrays(arrays: Uint8Array[]): Uint8Array {
				const totalLength = arrays.reduce((acc, curr) => acc + curr.length, 0);
				let mergedArray = new Uint8Array(totalLength);
				let offset = 0;

				arrays.forEach((item) => {
					mergedArray.set(item, offset);
					offset += item.length;
				});

				return mergedArray;
			}

			window
				// @ts-expect-error
				.fetchCORS(...data.payload.args)
				.then(async (response: Response) => {
					const chunks = [];
					if (response.body) {
						const reader = response.body.getReader();
						while (true) {
							const { done, value } = await reader.read();
							if (done) break;
							chunks.push(value);
						}
					}
					const body = combineUint8Arrays(chunks);

					iframes[data.payload.context]?.contentWindow?.postMessage(
						{
							event: "fetchResponse",
							payload: {
								id: data.payload.id,
								response: {
									url: response.url,
									body,
									headers: response.headers.entries().toArray(),
									status: response.status,
									statusText: response.statusText,
								},
							},
						},
						getWebserverUrl(),
					);
				})
				.catch((error: any) => {
					iframes[data.payload.context]?.contentWindow?.postMessage({ event: "fetchError", payload: { id: data.payload.id, error } }, getWebserverUrl());
				});
		}
	});

	const nonNull = <T,>(o: T | null): o is T => o != null;
	$: instances = profile.keys
		.filter(nonNull)
		.reduce((prev, current) => prev.concat(current.children ? [current, ...current.children] : current), [] as ActionInstance[])
		.concat(profile.sliders.filter(nonNull))
		.concat(profile.infobars.filter(nonNull));

	$: inspected = typeof $inspectedInstance == "string" ? (instances.find((i) => i.context == $inspectedInstance) ?? null) : null;
	$: if (!inspected) showIconEditor = false;

	listen("plugin_reloaded", ({ payload }: { payload: string }) => {
		for (const instance of instances) {
			if (instance.action.plugin == payload && iframes[instance.context]) {
				iframes[instance.context].src += "";
				if ($inspectedInstance == instance.context) {
					invoke("switch_property_inspector", { new: instance.context });
				}
			}
		}
	});
</script>

<svelte:window
	on:keydown={(event) => {
		if (event.key == "Escape" && iframePopupsOpen.length > 0) {
			closePopup(iframePopupsOpen[iframePopupsOpen.length - 1]);
		}
	}}
/>

<div class="flex flex-col shrink-0 min-h-64" class:grow={!customHeight} class:max-h-96={!customHeight} style:height={customHeight ? `${customHeight}px` : undefined}>
<div
	role="separator"
	aria-orientation="horizontal"
	title={$t("property_inspector.drag_to_resize_double_click_to")}
	class="h-1.5 shrink-0 cursor-row-resize bg-neutral-700 hover:bg-blue-500 transition-colors"
	class:bg-blue-500={resizing}
	on:pointerdown|preventDefault={startResize}
	on:dblclick={resetHeight}
/>
<div class="grow min-h-0 overflow-auto bg-neutral-800 border-t border-neutral-700" bind:this={iframeContainer}>
	<button
		bind:this={iframeClosePopup}
		on:click={() => closePopup(iframePopupsOpen[iframePopupsOpen.length - 1])}
		class="absolute top-2 right-2 text-2xl text-neutral-300 font-bold hidden"
	>
		✕
	</button>
	{#if !inspected}
		<div class="flex items-center justify-center h-48 text-sm text-neutral-300">{$t("property_inspector.select_the_key_whose_action_you")}</div>
	{/if}
	{#if inspected}
		<div class="px-4 pt-2 text-sm text-neutral-300 border-b border-neutral-700">{groupOf[inspected.action.uuid] ? `${groupOf[inspected.action.uuid]} : ` : ""}{inspected.action.name}</div>
		<IconHeader bind:instance={inspected} onOpenEditor={() => (showIconEditor = true)} />
		{#if inspected.action.uuid == "com.hotspot.streamdock.profile.rotate"}
			<SceneShiftSettings bind:instance={inspected} device={device.id} />
		{/if}
		{#if inspected.action.uuid == "com.hotspot.streamdock.page.goto" || inspected.action.uuid == "com.hotspot.streamdock.page.indicator"}
			<PageSettings bind:instance={inspected} device={device.id} />
		{/if}
		{#if showIconEditor}
			<InstanceEditor bind:instance={inspected} bind:showEditor={showIconEditor} />
		{/if}
	{/if}
	{#each instances as instance (instance.context)}
		{#if instance.action.property_inspector}
			<iframe
				title={$t("property_inspector.title")}
				class="w-full h-full hidden"
				class:block!={$inspectedInstance == instance.context}
				src={getWebserverUrl(instance.action.property_inspector + "|opendeck_property_inspector")}
				name={instance.context}
				bind:this={iframes[instance.context]}
				on:load={(event) => iframeOnLoad(event, instance)}
			/>
		{/if}
	{/each}
</div>
</div>
