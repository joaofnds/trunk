import type { RefVisibility } from "../command-arguments.js";
import { readPreference, updatePreference } from "../settings/preferences.js";
import { savedRecord, savedStrings } from "../settings/saved-values.js";

const VISIBILITY_KEY = "ref_visibility";

const lastSaves = new Map<string, Promise<unknown>>();

/** Settles once what the user hid in this repository is saved. It waits for no
 *  other repository, whose save under way would hold this one's graph back. */
export async function savedRefVisibilitySettled(
	repoPath: string,
): Promise<void> {
	await lastSaves.get(repoPath);
}

export async function getRefVisibility(
	repoPath: string,
): Promise<RefVisibility> {
	await savedRefVisibilitySettled(repoPath);
	const saved = await readPreference(VISIBILITY_KEY);
	const every = savedRecord(saved);
	const { hiddenRefs, hiddenStashes } = savedRecord(every[repoPath]);

	return {
		hiddenRefs: savedStrings(hiddenRefs),
		hiddenStashes: savedStrings(hiddenStashes),
	};
}

export function setRefVisibility(
	repoPath: string,
	visibility: RefVisibility,
): Promise<void> {
	const saving = updatePreference(VISIBILITY_KEY, (every) => ({
		...savedRecord(every),
		[repoPath]: visibility,
	}));
	lastSaves.set(repoPath, Promise.allSettled([saving]));

	return saving;
}
