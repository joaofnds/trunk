import { reportErrorToast } from "../error-report.js";
import { isTrunkError } from "../invoke.js";
import { showToast } from "../toast.svelte.js";

export function reportUnsaved(path: string, error: unknown): void {
	if (isTrunkError(error) && typeof error.working_revision === "string") {
		showToast(
			`Your resolution is in ${path}. Use + on that file to stage it when ready. ${error.message}`,
			"error",
		);
	} else {
		reportErrorToast(error, "Save failed");
	}
}
