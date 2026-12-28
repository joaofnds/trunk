import type { RebasePreviewTarget } from "../command-arguments.js";
import type { OpenMessageEditor } from "../message-editor.js";
import type { MenuAction } from "../native-menu.js";
import { mergeBranch, rebaseBranch } from "./branch-op.js";
import type { MenuRef } from "./shown-ref.js";

interface Integration {
	readonly repoPath: string;
	readonly head: string | null;
	readonly openMessageEditor: OpenMessageEditor;
}

export function integrationEntries(
	ref: MenuRef,
	{ repoPath, head, openMessageEditor }: Integration,
): MenuAction[] {
	if (head === null) return [];

	return [
		{
			text: `Merge ${ref.shown} into ${head}`,
			action: () => mergeBranch({ repoPath, branch: ref, openMessageEditor }),
		},
		{
			text: `Rebase ${head} onto ${ref.shown}`,
			action: () => rebaseBranch({ repoPath, onto: ref }),
		},
	];
}

export function interactiveRebaseEntry(
	{ shown, refName }: MenuRef,
	open: (target: RebasePreviewTarget) => void,
): MenuAction {
	return {
		text: `Interactive Rebase ${shown}…`,
		action: () => open({ kind: "branch", refName }),
	};
}
