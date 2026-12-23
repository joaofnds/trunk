import type { RebasePreviewTarget } from "../command-arguments.js";
import type { MenuAction } from "../native-menu.js";
import { mergeBranch, rebaseBranch } from "./branch-op.js";

export type OpenMessageEditor = (
	defaultValue: string,
	title: string,
) => Promise<string | null>;

/** The ref a menu acts on. */
export interface MenuRef {
	readonly shown: string;
	/** Its full name. Git resolves a short one against the tags first, so a tag
	 *  that shares a branch's short name would take the branch's place. */
	readonly refName: string;
}

interface Integration {
	readonly repoPath: string;
	/** The branch checked out, or undefined while HEAD is detached. */
	readonly head: string | undefined;
	readonly openMessageEditor?: OpenMessageEditor;
	readonly onDone?: () => Promise<void> | void;
}

/** What brings `ref` and the checked-out branch together, or nothing while HEAD
 *  is detached. */
export function integrationEntries(
	{ shown, refName }: MenuRef,
	{ repoPath, head, openMessageEditor, onDone }: Integration,
): MenuAction[] {
	if (head === undefined) return [];

	return [
		{
			text: `Merge ${shown} into ${head}`,
			action: () =>
				mergeBranch({ repoPath, branch: refName, openMessageEditor, onDone }),
		},
		{
			text: `Rebase ${head} onto ${shown}`,
			action: () => rebaseBranch({ repoPath, ontoBranch: refName, onDone }),
		},
	];
}

export function interactiveRebaseEntry(
	{ shown, refName }: MenuRef,
	open: ((target: RebasePreviewTarget) => void) | undefined,
): MenuAction {
	return {
		text: `Interactive Rebase ${shown}...`,
		action: () => open?.({ kind: "branch", refName }),
	};
}
