<script lang="ts">
	import { invoke } from "@tauri-apps/api/core";
	import { onMount } from "svelte";

	let src = "";
	let img: HTMLImageElement;
	let sample: HTMLCanvasElement;
	let loupe: HTMLCanvasElement;
	let mouse = { x: 0, y: 0 };
	let start: { x: number; y: number } | null = null;
	let rgb: [number, number, number] = [0, 0, 0];
	// The window is resized after it is created: the size is followed, not read once.
	let innerWidth = window.innerWidth;
	let innerHeight = window.innerHeight;

	const ZOOM = 6;
	const LW = 175;
	const LH = 120;

	onMount(async () => {
		src = (await invoke<string | null>("get_capture_image")) ?? "";
		if (!src) cancel();
	});

	function onLoad() {
		sample = document.createElement("canvas");
		sample.width = img.naturalWidth;
		sample.height = img.naturalHeight;
		sample.getContext("2d", { willReadFrequently: true })!.drawImage(img, 0, 0);
	}

	$: ratio = img?.naturalWidth ? img.naturalWidth / innerWidth : 1;
	$: sel = start ? { x: Math.min(start.x, mouse.x), y: Math.min(start.y, mouse.y), w: Math.abs(mouse.x - start.x), h: Math.abs(mouse.y - start.y) } : null;

	function move(event: MouseEvent) {
		mouse = { x: event.clientX, y: event.clientY };
		if (!sample || !loupe) return;
		const px = Math.min(sample.width - 1, Math.max(0, Math.round(mouse.x * ratio)));
		const py = Math.min(sample.height - 1, Math.max(0, Math.round(mouse.y * ratio)));
		const data = sample.getContext("2d")!.getImageData(px, py, 1, 1).data;
		rgb = [data[0], data[1], data[2]];
		const ctx = loupe.getContext("2d")!;
		ctx.imageSmoothingEnabled = false;
		ctx.clearRect(0, 0, LW, LH);
		ctx.drawImage(sample, px - LW / ZOOM / 2, py - LH / ZOOM / 2, LW / ZOOM, LH / ZOOM, 0, 0, LW, LH);
		ctx.fillStyle = "#1e8fd0";
		ctx.fillRect(LW / 2 - 1, 0, 3, LH);
		ctx.fillRect(0, LH / 2 - 1, LW, 3);
	}

	function down(event: MouseEvent) {
		if (event.button == 2) return cancel();
		start = { x: event.clientX, y: event.clientY };
	}

	async function up() {
		if (!start || !sel || sel.w < 4 || sel.h < 4) {
			start = null;
			return;
		}
		const out = document.createElement("canvas");
		out.width = Math.round(sel.w * ratio);
		out.height = Math.round(sel.h * ratio);
		out.getContext("2d")!.drawImage(sample, Math.round(sel.x * ratio), Math.round(sel.y * ratio), out.width, out.height, 0, 0, out.width, out.height);
		await invoke("finish_capture", { data: out.toDataURL("image/png") });
	}

	function cancel() {
		invoke("finish_capture", { data: null });
	}

	$: loupeLeft = mouse.x + 20 + LW > innerWidth ? mouse.x - LW - 20 : mouse.x + 20;
	$: loupeTop = mouse.y + 20 + LH + 44 > innerHeight ? mouse.y - LH - 64 : mouse.y + 20;
</script>

<svelte:window bind:innerWidth bind:innerHeight on:keydown={(e) => e.key == "Escape" && cancel()} on:contextmenu|preventDefault />

<div class="fixed inset-0 overflow-hidden cursor-crosshair select-none" on:mousemove={move} on:mousedown={down} on:mouseup={up} role="presentation">
	{#if src}
		<img bind:this={img} {src} on:load={onLoad} alt="" class="absolute inset-0 w-full h-full pointer-events-none" draggable="false" />
		<div class="absolute inset-0 bg-black/40 pointer-events-none" style={sel ? `clip-path: polygon(0 0,100% 0,100% 100%,0 100%,0 0,${sel.x}px ${sel.y}px,${sel.x}px ${sel.y + sel.h}px,${sel.x + sel.w}px ${sel.y + sel.h}px,${sel.x + sel.w}px ${sel.y}px,${sel.x}px ${sel.y}px)` : ""}></div>
		{#if sel}
			<div class="absolute border border-sky-400 pointer-events-none" style="left:{sel.x}px;top:{sel.y}px;width:{sel.w}px;height:{sel.h}px"></div>
		{/if}
		<div class="absolute pointer-events-none text-xs text-white" style="left:{loupeLeft}px;top:{loupeTop}px">
			<canvas bind:this={loupe} width={LW} height={LH} class="border-2 border-white bg-black"></canvas>
			<div class="mt-1 drop-shadow">{sel ? `${Math.round(sel.w * ratio)} × ${Math.round(sel.h * ratio)}` : `${Math.round(mouse.x * ratio)}, ${Math.round(mouse.y * ratio)}`}</div>
			<div class="drop-shadow">RGB:({rgb.join(", ")})</div>
		</div>
	{/if}
</div>

<style>
	:global(html, body) {
		background: transparent;
	}
</style>
