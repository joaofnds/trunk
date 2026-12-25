import type { FileStatus } from "../command-replies.js";
import { ask } from "../dialog.js";

export function isUntracked(unstaged: FileStatus): boolean {
	return unstaged.status === "New";
}

export function confirmFileDiscard(file: {
	readonly name: string;
	readonly untracked: boolean;
}): Promise<boolean> {
	if (file.untracked) {
		return ask(
			`Delete ${file.name}? This file is untracked and will be permanently removed. This cannot be undone.`,
			{ title: "Delete File", kind: "warning", okLabel: "Delete" },
		);
	}

	return ask(`Discard changes to ${file.name}? This cannot be undone.`, {
		title: "Discard Changes",
		kind: "warning",
		okLabel: "Discard",
	});
}
