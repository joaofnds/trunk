import type { StagingAction } from "../../lib/working-tree-file.js";

/** What the owner of a diff hands back for a staging action, so the panel can
 *  tell it the action landed. */
export function stagingCompletion(
	complete: (emptiedBy?: StagingAction) => Promise<void>,
) {
	return { isCurrent: () => true, complete };
}
