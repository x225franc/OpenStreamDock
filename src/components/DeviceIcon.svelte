<script lang="ts">
	// Miniature of the physical device, shown under the device selector so the model is recognisable at a glance.
	export let kind: "n3e" | "generic" = "n3e";
	export let rows: number = 3;
	export let columns: number = 3;
</script>

{#if kind == "n3e"}
	<svg viewBox="0 0 178 108" class="w-full block" role="img" aria-label="Mirabox N3E">
		<rect x="1.5" y="1.5" width="175" height="105" rx="9" fill="none" stroke="#f5f5f5" stroke-width="3" />
		{#each [0, 1] as r}
			{#each [0, 1, 2] as c}
				<rect x={22 + c * 25} y={19 + r * 25} width="22" height="22" rx="2.5" fill="#f5f5f5" />
			{/each}
		{/each}
		<circle cx="131" cy="41" r="19" fill="#f5f5f5" />
		{#each [32, 57, 83, 116, 149] as cx}
			<circle {cx} cy="88" r="8.5" fill="#f5f5f5" />
		{/each}
	</svg>
{:else}
	<svg viewBox="0 0 214 132" class="w-full" role="img" aria-label="Device">
		<rect x="2" y="2" width="210" height="128" rx="10" fill="none" stroke="#e5e5e5" stroke-width="3" />
		{#each Array(rows) as _, r}
			{#each Array(columns) as _, c}
				<rect x={20 + c * (174 / columns)} y={16 + r * (100 / rows)} width={174 / columns - 6} height={100 / rows - 6} rx="3" fill="#f5f5f5" />
			{/each}
		{/each}
	</svg>
{/if}
