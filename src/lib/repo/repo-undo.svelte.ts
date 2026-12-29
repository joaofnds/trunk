import { untrack } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import { CoalescedTask } from "../coalesced-task.js";
import type { CommitToUndo, DeletedBranch } from "../command-replies.js";
import { forDisplay, MAX_PATH_CHARS } from "../display-text.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { deletedReport } from "../refs/branch-delete.js";
import {
	deletionToUndo,
	pendingRedo,
	pushRedo,
	type RedoEntry,
	reofferDeletion,
	takeDeletion,
	takeRedo,
} from "../refs/undo-redo.svelte.js";
import { subscribeToRepoChanges } from "../repo-change-subscription.js";
import type { Scheduler } from "../scheduler.js";
import { clearErrorToasts, showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";

// A branch made since under the same name, or a commit the repository no longer has,
// refuses every later try too, so the entry goes rather than staying on offer to fail
// the same way.
const UNDO_NEVER_LANDS = new Set<TrunkError["code"]>([
	"branch_exists",
	"restore_missing",
]);
const REDO_NEVER_LANDS: Record<RedoEntry["kind"], Set<TrunkError["code"]>> = {
	commit: new Set(["redo_missing"]),
	delete: new Set([
		"redo_missing",
		"redo_stale",
		"cannot_delete_head",
		"worktree_changed",
	]),
};

interface RepoUndoView {
	repoPath(): string;
	shownHeadOid(): string | null;
}

interface UndoState {
	readonly commitToUndo: CommitToUndo | null;
	readonly headOid: string | null;
	readonly midOperation: boolean;
}

/** An undo or redo moves HEAD, and the next one is decided against where it
 *  lands. A second Undo pressed meanwhile would undo a second commit, and a
 *  Redo would meet the old position, be refused, and bury the commit just
 *  undone. */
export class RepoUndo {
	/** A pending redo names the position it belongs on, and offering it
	 *  anywhere else would move the branch off history the user made since. */
	#state = $state.raw<UndoState | null>(null);
	/** Each repository is held on its own, since the view follows the active
	 *  tab. */
	readonly #movingHeadIn = new SvelteSet<string>();

	readonly #deletion = $derived.by(() =>
		this.#state === null
			? null
			: deletionToUndo(this.view.repoPath(), this.#state),
	);
	readonly #commit = $derived.by(() =>
		this.view.shownHeadOid() === null || this.#state === null
			? null
			: this.#state.commitToUndo,
	);
	readonly #redo = $derived.by(() => {
		if (this.#state === null) return null;

		const next = pendingRedo(this.view.repoPath());
		if (next?.headOid !== this.#state.headOid) return null;

		if (next.kind === "commit" && this.#state.midOperation) return null;

		return next;
	});

	readonly canUndo = $derived.by(
		() => !this.#moving && (this.#deletion !== null || this.#commit !== null),
	);
	readonly canRedo = $derived.by(() => !this.#moving && this.#redo !== null);

	readonly undoLabel = $derived.by(() => {
		if (this.#deletion) return `Undo ${deleteOf(this.#deletion)}`;

		return this.#commit ? `Undo ${commitOf(this.#commit)}` : "Undo";
	});
	readonly redoLabel = $derived.by(() => {
		if (this.#redo === null) return "Redo";

		return this.#redo.kind === "delete"
			? `Redo ${deleteOf(this.#redo.deleted)}`
			: `Redo ${commitOf(this.#redo.undone)}`;
	});

	constructor(
		private readonly view: RepoUndoView,
		private readonly scheduler: Scheduler,
	) {
		$effect(() => {
			const path = view.repoPath();
			return untrack(() => this.#follow(path));
		});
	}

	/** Undo decides between a delete and a commit against HEAD as it is when
	 *  pressed, since what is on show can trail a commit that just landed. */
	async undo(): Promise<void> {
		if (!this.canUndo) return;

		const path = this.view.repoPath();
		const shownHeadOid = this.view.shownHeadOid();
		await this.#movingHead(path, async () => {
			try {
				await this.#undoLatest(path, { shownHeadOid });
			} catch (error) {
				reportErrorToast(error, "Could not undo");
			}
		});
	}

	async redo(): Promise<void> {
		if (!this.canRedo) return;

		const path = this.view.repoPath();
		const entry = takeRedo(path);
		if (entry === null) return;

		await this.#movingHead(path, async () => {
			try {
				await take(path, entry);
			} catch (error) {
				if (!refusedFor(REDO_NEVER_LANDS[entry.kind], error)) {
					pushRedo(path, entry);
				}
				reportErrorToast(error, "Could not redo");
			}
		});
	}

	async #undoLatest(
		path: string,
		{ shownHeadOid }: { readonly shownHeadOid: string | null },
	): Promise<void> {
		const now = await readUndoState(path);
		this.#show(path, now);

		if (deletionToUndo(path, now) !== null) {
			await undoDeletion(path, { seenHeadOid: now.headOid });
		} else if (now.commitToUndo !== null && shownHeadOid !== null) {
			await this.#undoCommit(path, now.commitToUndo, {
				expectedHeadOid: shownHeadOid,
			});
		}
	}

	get #moving(): boolean {
		return this.#movingHeadIn.has(this.view.repoPath());
	}

	async #movingHead(path: string, step: () => Promise<void>): Promise<void> {
		this.#movingHeadIn.add(path);
		try {
			await step();
		} finally {
			this.#movingHeadIn.delete(path);
		}
	}

	#follow(path: string): () => void {
		const refresh = new CoalescedTask(
			this.scheduler,
			async () => {
				const undo = await readUndoState(path);
				this.#show(path, undo);
			},
			() => this.#show(path, null),
		);
		refresh.request();
		const unsubscribe = subscribeToRepoChanges(path, refresh);

		return () => {
			refresh.dispose();
			unsubscribe();
		};
	}

	#show(path: string, state: UndoState | null): void {
		if (path === this.view.repoPath()) this.#state = state;
	}

	/** The backend refuses once HEAD is not `expectedHeadOid`, so a commit a pull
	 *  or the terminal made, which the graph has not shown yet, is never taken
	 *  back. */
	async #undoCommit(
		path: string,
		undone: CommitToUndo,
		{ expectedHeadOid }: { readonly expectedHeadOid: string },
	): Promise<void> {
		const { undone_oid, head_oid, next_to_undo } = await safeInvoke(
			"undo_commit",
			{
				path,
				expectedHeadOid,
			},
		);
		pushRedo(path, {
			kind: "commit",
			undone,
			undoneOid: undone_oid,
			headOid: head_oid,
		});
		this.#show(path, {
			commitToUndo: next_to_undo,
			headOid: head_oid,
			midOperation: false,
		});
		clearErrorToasts();
	}
}

async function readUndoState(path: string): Promise<UndoState> {
	const [commitToUndo, headOid, operation] = await Promise.all([
		safeInvoke("commit_to_undo", { path }),
		safeInvoke("head_oid", { path }),
		safeInvoke("get_operation_state", { path }),
	]);
	return { commitToUndo, headOid, midOperation: operation !== null };
}

async function undoDeletion(
	path: string,
	{ seenHeadOid }: { readonly seenHeadOid: string | null },
): Promise<void> {
	const deleted = takeDeletion(path);
	if (deleted === null) return;

	try {
		await safeInvoke("restore_branch", {
			path,
			deletion: deleted.deletion,
			seenHeadOid,
		});
		pushRedo(path, { kind: "delete", deleted, headOid: seenHeadOid });
		showToast(`Restored branch ${named(deleted)}`, "success");
	} catch (error) {
		if (!refusedFor(UNDO_NEVER_LANDS, error)) reofferDeletion(path, deleted);
		throw error;
	}
}

async function take(path: string, entry: RedoEntry): Promise<void> {
	if (entry.kind === "commit") {
		await safeInvoke("redo_commit", {
			path,
			undoneOid: entry.undoneOid,
			expectedHeadOid: entry.headOid,
		});
		clearErrorToasts();
		return;
	}

	const deleted = await safeInvoke("redo_branch_delete", {
		path,
		branchName: entry.deleted.name,
		expectedTip: entry.deleted.tip,
	});
	reofferDeletion(path, deleted);
	showToast(deletedReport(deleted), "success");
}

function refusedFor(
	codes: ReadonlySet<TrunkError["code"]>,
	error: unknown,
): boolean {
	return error instanceof TrunkError && codes.has(error.code);
}

function deleteOf(deleted: DeletedBranch): string {
	return `delete of branch ${named(deleted)}`;
}

function commitOf({ summary }: CommitToUndo): string {
	return `commit "${forDisplay(summary)}"`;
}

function named(deleted: DeletedBranch): string {
	return forDisplay(deleted.name, MAX_PATH_CHARS);
}
