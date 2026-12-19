<script lang="ts">
	import "../app.css";
	import DialogHost from "../components/DialogHost.svelte";

	// The browser's own right-click menu (Back, Refresh, Print, Inspect...) is useless in an app.
	// Keep it in text fields (cut/copy/paste) and in development builds (Inspect).
	function hideBrowserMenu(event: MouseEvent) {
		if (import.meta.env.DEV) return;
		const target = event.target;
		if (target instanceof HTMLElement && target.closest("input, textarea, [contenteditable=true]")) return;
		event.preventDefault();
	}
</script>

<svelte:window on:contextmenu={hideBrowserMenu} />

<slot />
<DialogHost />
