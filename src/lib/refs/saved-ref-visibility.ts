import type { RefVisibility } from "../command-arguments.js";
import {
	finishBeforeUpdate,
	readPreference,
	savePreference,
} from "../settings/preferences.js";
import { savedRecord, savedStrings } from "../settings/saved-values.js";
import { WorkQueue } from "../work-queue.js";

const VISIBILITY_KEY = "ref_visibility";

// One preference holds what every repository hides, so each save must finish
// before the next one reads it.
const saves = new WorkQueue();
const lastSaves = new Map<string, Promise<unknown>>();
finishBeforeUpdate(() => saves.settled());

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
	const every = savedRecord(await readPreference(VISIBILITY_KEY));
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
	const saved = saves.run(async () => {
		const every = savedRecord(await readPreference(VISIBILITY_KEY));
		await savePreference(VISIBILITY_KEY, { ...every, [repoPath]: visibility });
	});
	lastSaves.set(repoPath, saves.settled());

	return saved;
}
