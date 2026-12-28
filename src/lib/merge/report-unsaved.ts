import { reportErrorToast, showFailure } from "../error-report.js";
import { TrunkError } from "../trunk-error.js";

export function reportUnsaved(path: string, error: unknown): void {
	if (error instanceof TrunkError && error.workingRevision !== null) {
		showFailure(
			`Your resolution is in ${path}. Use + on that file to stage it when ready. ${error.message}`,
			error,
		);
	} else {
		reportErrorToast(error, "Could not save the resolution");
	}
}
