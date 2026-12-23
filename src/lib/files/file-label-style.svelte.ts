import { getContext, onMount, setContext } from "svelte";
import { subscribeToAppEvent } from "../app-event.js";
import type { FileLabelStyle } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";

function isFileLabelStyle(value: unknown): value is FileLabelStyle {
	return value === "filename-first" || value === "full-path";
}

interface FileLabels {
	readonly current: FileLabelStyle;
}

export const FILE_LABEL_STYLE = Symbol("file-label-style");
const defaults: FileLabels = { current: "filename-first" };

export function getFileLabelStyle(): FileLabels {
	return getContext<FileLabels | undefined>(FILE_LABEL_STYLE) ?? defaults;
}

/** The native View menu owns the saved choice. All mounted rows share this one subscription. */
export function provideFileLabelStyle(): void {
	let current = $state<FileLabelStyle>(defaults.current);
	setContext<FileLabels>(FILE_LABEL_STYLE, {
		get current() {
			return current;
		},
	});

	onMount(() => {
		let disposed = false;
		let chosen = false;
		function reportLoadError() {
			if (!disposed) showToast("Could not load file label style", "error");
		}
		const changes = subscribeToAppEvent<unknown>(
			"file-label-style-changed",
			(style) => {
				if (!isFileLabelStyle(style)) return;
				chosen = true;
				current = style;
			},
		);
		const failedSaves = subscribeToAppEvent(
			"file-label-style-save-failed",
			() => showToast("Could not save file label style", "error"),
		);
		failedSaves.registered.catch(reportLoadError);

		// Subscribe before reading so a menu choice made during startup wins.
		void changes.registered
			.catch(reportLoadError)
			.then(async () => {
				if (disposed || chosen) return;
				const saved = await safeInvoke("get_file_label_style");
				if (!disposed && !chosen && isFileLabelStyle(saved)) current = saved;
			})
			.catch(() => {
				if (!chosen) reportLoadError();
			});

		return () => {
			disposed = true;
			changes.stop();
			failedSaves.stop();
		};
	});
}
