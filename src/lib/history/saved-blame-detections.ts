import type { Detection } from "../command-arguments.js";
import { readPreference, updatePreference } from "../settings/preferences.js";
import { savedRecord } from "../settings/saved-values.js";
import { storedDetections } from "./blame-options.js";

const BLAME_OPTIONS_KEY = "blame_options";

/** What blame looks past in each repository the reader set it in. */
export async function readBlameDetections(): Promise<
	Record<string, Detection>
> {
	const saved = await readPreference(BLAME_OPTIONS_KEY);
	return storedDetections(saved);
}

/** Saves what blame looks past in one repository, leaving alone every other one and
 *  any option another version keeps beside it. */
export function saveBlameDetection(
	repoPath: string,
	detection: Detection,
): Promise<void> {
	return updatePreference(BLAME_OPTIONS_KEY, (saved) => {
		const every = savedRecord(saved);

		return {
			...every,
			[repoPath]: { ...savedRecord(every[repoPath]), detection },
		};
	});
}
