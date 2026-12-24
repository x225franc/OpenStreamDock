import type { Action } from "./Action.ts";
import type { Context } from "./Context.ts";

import { type Writable, writable } from "svelte/store";

export const inspectedInstance: Writable<string | Context | null> = writable(null);

import { invoke } from "@tauri-apps/api/core";
let old: string | Context | null = null;
inspectedInstance.subscribe(async (value) => {
	await invoke("switch_property_inspector", {
		old: typeof old == "string" ? old : null,
		new: typeof value == "string" ? value : null,
	});
	old = value;
});

/** Multi Action and Toggle Action on keys, and Operation Flow's knob actions: actions that hold a list of child actions. */
export function isParentAction(uuid: string): boolean {
	return (
		uuid == "opendeck.multiaction" ||
		uuid == "opendeck.toggleaction" ||
		uuid == "com.hotspot.streamdock.multiactions.LunBo" ||
		uuid == "com.hotspot.streamdock.multiactions.random" ||
		uuid == "com.hotspot.streamdock.multiactions.ActionTrigger" ||
		uuid == "com.hotspot.streamdock.multiactions.ActionWheel" ||
		uuid == "com.hotspot.streamdock.system.KnobOperatingGroup"
	);
}

/** What each child of a knob action does, in order. */
export function knobChildLabels(uuid: string): string[] {
	switch (uuid) {
		case "com.hotspot.streamdock.multiactions.ActionTrigger":
			return ["Press", "Turn left", "Turn right"];
		case "com.hotspot.streamdock.multiactions.ActionWheel":
			return ["Action 1", "Action 2", "Action 3", "Action 4"];
		case "com.hotspot.streamdock.system.KnobOperatingGroup":
			return ["Action 1", "Action 2", "Action 3", "Action 4"];
		default:
			return [];
	}
}

export const inspectedParentAction: Writable<Context | null> = writable(null);

export const openContextMenu: Writable<{ context: Context; x: number; y: number } | null> = writable(null);
document.addEventListener("click", () => openContextMenu.set(null));
document.addEventListener("keydown", (event) => {
	if (event.key == "Escape") openContextMenu.set(null);
});
globalThis.addEventListener("blur", () => openContextMenu.set(null));

export type CopiedItem = { type: "instance"; source: Context } | { type: "action"; action: Action };
export const copiedItem: Writable<CopiedItem | null> = writable(null);
