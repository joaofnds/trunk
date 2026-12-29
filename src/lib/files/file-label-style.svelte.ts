import { getContext, onMount, setContext } from "svelte";
import { subscribeToAppEvent } from "../app-event.js";
import type { FileLabelStyle } from "../command-replies.js";
import { failureReport, showFailure } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";

interface FileLabels {
	readonly current: FileLabelStyle;
}

export const FILE_LABEL_STYLE = Symbol("file-label-style");
const defaults: FileLabels = { current: "filename-first" };

export function getFileLabelStyle(): FileLabels {
	return getContext<FileLabels | undefined>(FILE_LABEL_STYLE) ?? defaults;
}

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
		function reportLoadError(error: unknown) {
			if (disposed) return;

			showFailure(
				failureReport("Could not load file label style", error),
				error,
			);
		}
		const changes = subscribeToAppEvent("file-label-style-changed", (style) => {
			chosen = true;
			current = style;
		});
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
				if (!disposed && !chosen) current = saved;
			})
			.catch((error) => {
				if (!chosen) reportLoadError(error);
			});

		return () => {
			disposed = true;
			changes.stop();
			failedSaves.stop();
		};
	});
}
