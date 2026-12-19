import { writable } from "svelte/store";

/** Same shape as the options of `@tauri-apps/plugin-dialog`, so the calls read the same: the difference is that the box is drawn inside the window instead of by the operating system. */
export type DialogOptions = {
	title?: string;
	kind?: "info" | "warning" | "error";
	okLabel?: string;
	cancelLabel?: string;
	buttons?: { ok?: string; cancel?: string };
};

export type DialogRequest = {
	id: number;
	title: string;
	text: string;
	kind: "info" | "warning" | "error";
	okLabel: string;
	/** null for a plain message, which has only one button. */
	cancelLabel: string | null;
	resolve: (confirmed: boolean) => void;
};

export const dialogs = writable<DialogRequest[]>([]);

let nextId = 1;

function push(request: Omit<DialogRequest, "id">) {
	dialogs.update((list) => [...list, { ...request, id: nextId++ }]);
}

export function ask(text: unknown, options: DialogOptions = {}): Promise<boolean> {
	return new Promise((resolve) =>
		push({
			title: options.title ?? "",
			text: String(text),
			kind: options.kind ?? "info",
			okLabel: options.okLabel ?? options.buttons?.ok ?? "Yes",
			cancelLabel: options.cancelLabel ?? options.buttons?.cancel ?? "No",
			resolve,
		}),
	);
}

export function message(text: unknown, options: DialogOptions = {}): Promise<void> {
	return new Promise((resolve) =>
		push({
			title: options.title ?? "",
			text: String(text),
			kind: options.kind ?? "info",
			okLabel: options.okLabel ?? options.buttons?.ok ?? "OK",
			cancelLabel: null,
			resolve: () => resolve(),
		}),
	);
}

export function answerDialog(id: number, confirmed: boolean) {
	dialogs.update((list) => {
		const request = list.find((r) => r.id == id);
		request?.resolve(confirmed);
		return list.filter((r) => r.id != id);
	});
}
