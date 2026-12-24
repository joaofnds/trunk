import { untrack } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import { CoalescedTask } from "../coalesced-task.js";
import type { DeletedBranch } from "../command-replies.js";
import { forDisplay, MAX_PATH_CHARS } from "../display-text.js";
import { reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke, type TrunkError } from "../invoke.js";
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

// A branch made since under the same name, or a commit the repository no
// longer has, refuses every later try too, so the entry goes rather than staying
// on offer to fail the same way. A redo delete meets the same once a worktree
// checks the branch out, rebases it or bisects from it, which is a new action on it.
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
	/** The commit the graph shows as HEAD, or null before it has shown one. Undo
	 *  takes back this commit and no other. */
	shownHeadOid(): string | null;
}

/** Where a repository is, which decides what Undo takes back in it. */
interface UndoState {
	readonly canUndoCommit: boolean;
	readonly headOid: string | null;
}

/**
 * What Undo and Redo do in the repository on show. Construct during component
 * initialisation.
 *
 * An undo or redo moves HEAD, and the next one is decided against where it
 * lands. A second Undo pressed meanwhile would undo a second commit, and a Redo
 * would meet the old position, be refused, and bury the commit just undone.
 */
export class RepoUndo {
	/** Read again whenever the repository changes. A pending redo names the
	 *  position it belongs on, and offering it anywhere else would move the branch
	 *  off history the user made since. Null while where HEAD is is not known, when
	 *  nothing is offered. */
	#state = $state.raw<UndoState | null>(null);
	/** Each repository is held on its own, since the view follows the active
	 *  tab. */
	readonly #movingHeadIn = new SvelteSet<string>();

	readonly #deletion = $derived.by(() =>
		this.#state === null
			? null
			: deletionToUndo(this.view.repoPath(), this.#state),
	);
	readonly #redo = $derived.by(() => {
		if (this.#state === null) return null;

		const next = pendingRedo(this.view.repoPath());
		return next?.headOid === this.#state.headOid ? next : null;
	});

	readonly canUndo = $derived.by(
		() =>
			!this.#moving &&
			(this.#deletion !== null ||
				(this.#state?.canUndoCommit === true &&
					this.view.shownHeadOid() !== null)),
	);
	readonly canRedo = $derived.by(() => !this.#moving && this.#redo !== null);

	readonly undoLabel = $derived(
		this.#deletion ? `Undo delete of branch ${named(this.#deletion)}` : "Undo",
	);
	readonly redoLabel = $derived(
		this.#redo?.kind === "delete"
			? `Redo delete of branch ${named(this.#redo.deleted)}`
			: "Redo",
	);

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
				await this.#undoLatest(path, shownHeadOid);
			} catch (e) {
				reportErrorToast(e, "Undo failed");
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
				await take(entry);
			} catch (e) {
				if (!refusedFor(REDO_NEVER_LANDS[entry.kind], e)) pushRedo(entry);
				reportErrorToast(e, "Redo failed");
			}
		});
	}

	async #undoLatest(path: string, shownHeadOid: string | null): Promise<void> {
		const now = await readUndoState(path);
		this.#show(path, now);

		if (deletionToUndo(path, now) !== null)
			await undoDeletion(path, now.headOid);
		else if (now.canUndoCommit && shownHeadOid !== null)
			await this.#undoCommit(path, shownHeadOid);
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

	/** Reads the state of the repository at `path` now and at each change to it,
	 *  until the returned stop is called. */
	#follow(path: string): () => void {
		const refresh = new CoalescedTask(
			this.scheduler,
			async () => this.#show(path, await readUndoState(path)),
			{ onError: () => this.#show(path, null) },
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
	async #undoCommit(path: string, expectedHeadOid: string): Promise<void> {
		const { undone_oid, head_oid } = await safeInvoke("undo_commit", {
			path,
			expectedHeadOid,
		});
		pushRedo({
			kind: "commit",
			undoneOid: undone_oid,
			headOid: head_oid,
			repoPath: path,
		});
		this.#show(path, { canUndoCommit: true, headOid: head_oid });
		clearErrorToasts();
	}
}

async function readUndoState(path: string): Promise<UndoState> {
	const [canUndoCommit, headOid] = await Promise.all([
		safeInvoke("check_undo_available", { path }),
		safeInvoke("head_oid", { path }),
	]);
	return { canUndoCommit, headOid };
}

async function undoDeletion(
	path: string,
	seenHeadOid: string | null,
): Promise<void> {
	const deleted = takeDeletion(path);
	if (deleted === null) return;

	try {
		await safeInvoke("restore_branch", {
			path,
			deletion: deleted.deletion,
			seenHeadOid,
		});
		pushRedo({ kind: "delete", deleted, headOid: seenHeadOid, repoPath: path });
		showToast(`Restored branch ${named(deleted)}`);
	} catch (e) {
		if (!refusedFor(UNDO_NEVER_LANDS, e)) reofferDeletion(path, deleted);
		throw e;
	}
}

async function take(entry: RedoEntry): Promise<void> {
	if (entry.kind === "commit") {
		await safeInvoke("redo_commit", {
			path: entry.repoPath,
			undoneOid: entry.undoneOid,
			expectedHeadOid: entry.headOid,
			expectedRepoPath: entry.repoPath,
		});
		clearErrorToasts();
		return;
	}

	const deleted = await safeInvoke("redo_branch_delete", {
		path: entry.repoPath,
		branchName: entry.deleted.name,
		expectedTip: entry.deleted.tip,
	});
	reofferDeletion(entry.repoPath, deleted);
	showToast(deletedReport(deleted));
}

function refusedFor(
	codes: ReadonlySet<TrunkError["code"]>,
	error: unknown,
): boolean {
	return isTrunkError(error) && codes.has(error.code);
}

function named(deleted: DeletedBranch): string {
	return forDisplay(deleted.name, MAX_PATH_CHARS);
}
