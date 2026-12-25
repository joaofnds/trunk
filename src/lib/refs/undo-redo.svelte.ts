import { SvelteMap } from "svelte/reactivity";
import type { DeletedBranch } from "../command-replies.js";

/** Offered only while HEAD is still at `headOid`, since anything made since
 *  would be rewritten. `repoPath` names the repository, because a tab can be
 *  pointed at another one without remounting and two clones share every oid. */
export type RedoEntry =
	| {
			readonly kind: "commit";
			readonly undoneOid: string;
			readonly headOid: string;
			readonly repoPath: string;
	  }
	| {
			readonly kind: "delete";
			readonly deleted: DeletedBranch;
			readonly headOid: string | null;
			readonly repoPath: string;
	  };

function historyPerRepository<T>() {
	const stacks = new SvelteMap<string, readonly T[]>();

	return {
		push(repoPath: string, item: T): void {
			stacks.set(repoPath, [...(stacks.get(repoPath) ?? []), item]);
		},
		latest(repoPath: string): T | null {
			return stacks.get(repoPath)?.at(-1) ?? null;
		},
		take(repoPath: string): T | null {
			const stack = stacks.get(repoPath) ?? [];
			stacks.set(repoPath, stack.slice(0, -1));
			return stack.at(-1) ?? null;
		},
		forget(repoPath: string): void {
			stacks.delete(repoPath);
		},
	};
}

// History belongs to the repository rather than the tab, so every tab on it and
// every place a branch is deleted from share one.
const deletions = historyPerRepository<DeletedBranch>();
const redos = historyPerRepository<RedoEntry>();

export function recordDeletion(repoPath: string, deleted: DeletedBranch): void {
	deletions.push(repoPath, deleted);
	redos.forget(repoPath);
}

export function reofferDeletion(
	repoPath: string,
	deleted: DeletedBranch,
): void {
	deletions.push(repoPath, deleted);
}

export function takeDeletion(repoPath: string): DeletedBranch | null {
	return deletions.take(repoPath);
}

/** A delete is later than every commit while HEAD has not moved since it,
 *  and it is the latest left when what moved HEAD last cannot be undone. */
export function deletionToUndo(
	repoPath: string,
	now: { headOid: string | null; canUndoCommit: boolean },
): DeletedBranch | null {
	const deletion = deletions.latest(repoPath);
	if (deletion === null) return null;

	if (deletion.head_oid === now.headOid || !now.canUndoCommit) return deletion;

	return null;
}

export function pushRedo(entry: RedoEntry): void {
	redos.push(entry.repoPath, entry);
}

export function pendingRedo(repoPath: string): RedoEntry | null {
	return redos.latest(repoPath);
}

export function takeRedo(repoPath: string): RedoEntry | null {
	return redos.take(repoPath);
}
