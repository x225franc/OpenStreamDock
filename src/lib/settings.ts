export type Settings = {
	version: string;
	language: string;
	brightness: number;
	sleep_timeout_minutes: number;
	sleep_when_computer_locked: boolean;
	rotation: number;
	background: boolean;
	autolaunch: boolean;
	updatecheck: boolean;
	statistics: boolean;
	separatewine: boolean;
	developer: boolean;
	disableelgato: boolean;
	always_on_top: boolean;
	knob_boost: number;
	title_hidden: boolean;
	title_position: string;
	title_font: string;
	title_size: number;
	title_bold: boolean;
	title_italic: boolean;
	title_underline: boolean;
	title_color: string;
};

import { invoke } from "@tauri-apps/api/core";
import { type Writable, writable } from "svelte/store";
import { locale } from "./i18n.ts";

export const settings: Writable<Settings | null> = writable(null);
(async () => settings.set(await invoke("get_settings")))();
export const localisations: Writable<{ [plugin: string]: any } | null> = writable(null);
let loadedLanguage: string | null = null;
settings.subscribe(async (value) => {
	if (value) {
		await invoke("set_settings", { settings: value });
		// The translations only change with the language: reloading them on every setting made the brightness knob lag.
		if (value.language !== loadedLanguage) {
			loadedLanguage = value.language;
			locale.set(value.language);
			localisations.set(await invoke("get_localisations", { locale: value.language }));
		}
	}
});
