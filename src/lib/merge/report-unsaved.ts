import { reportErrorToast } from "../error-report.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";

export function reportUnsaved(path: string, error: unknown): void {
	if (error instanceof TrunkError && error.workingRevision !== null) {
		showToast(
			`Your resolution is in ${path}. Use + on that file to stage it when ready. ${error.message}`,
			"error",
		);
	} else {
		reportErrorToast(error, "Could not save the resolution");
	}
}
