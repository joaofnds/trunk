import { untrack } from "svelte";
import type {
	DiffRequestOptions,
	RebaseAction,
	RebasePreviewTarget,
} from "../command-arguments.js";
import type {
	CommitDetail,
	RebaseTodo,
	ReviewSnapshots,
	Thread,
} from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import {
	RevisionDetails,
	readCommitDetails,
	readCommitFile,
} from "../repo/revision-details.svelte.js";
import { RevisionDiff } from "../repo/revision-diff.svelte.js";
import { commentsForView } from "../review/comment-matching.js";
import type { ReviewComposerTarget } from "../review/review-composer.svelte.js";
import { showToast } from "../toast.svelte.js";
import type { RebaseBase } from "../types.js";

interface PreviewedRebase {
	readonly todo: RebaseTodo;
	readonly base: RebaseBase;
	readonly branchName: string;
}

export interface RebaseStep {
	readonly oid: string;
	readonly action: RebaseAction;
	readonly summary: string;
	readonly newMessage: string | null;
}

interface RebasePreviewView {
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly options: () => DiffRequestOptions;
	readonly onopen: () => void;
	/** The rebase ran, so the commits the graph and its panes name are gone. */
	readonly onrewritten: () => void;
}

/** The interactive rebase being planned: the commits it will replay, and the
 *  one the plan's focused row shows with a file of it. */
export class RebasePreview {
	readonly details = new RevisionDetails();
	readonly diff: RevisionDiff<string>;
	#previewed = $state.raw<PreviewedRebase | null>(null);
	#detailDismissed = $state(false);
	#openGeneration = 0;
	#focusGeneration = 0;

	constructor(private readonly view: RebasePreviewView) {
		this.diff = new RevisionDiff({
			repository: view.repository,
			source: () => this.details.detail?.oid ?? null,
			files: () => this.details.files,
			read: readCommitFile,
			onError: (error) => reportErrorToast(error, "Failed to load diff"),
		});
	}

	get previewed() {
		return this.#previewed;
	}

	/** The focused commit, unless the user closed its details. */
	get shownDetail(): CommitDetail | null {
		return this.#detailDismissed ? null : this.details.detail;
	}

	get composerTarget(): ReviewComposerTarget {
		return {
			context: "rebase",
			kind: "commit",
			commitOid: this.details.detail?.oid ?? null,
			compareBaseOid: null,
			filePath: this.diff.path,
		};
	}

	/** The comments of `threads` on the file on show. */
	commentsIn(threads: Thread[], snapshots: ReviewSnapshots): Thread[] {
		if (this.diff.path === null) return [];

		return commentsForView(
			threads,
			{
				kind: "commit",
				commitOid: this.details.detail?.oid ?? null,
				snapshots,
			},
			this.diff.path,
		);
	}

	async open(target: RebasePreviewTarget) {
		const path = this.view.repository();
		if (path === null) return;

		const generation = ++this.#openGeneration;
		const isCurrent = () =>
			path === this.view.repository() && generation === this.#openGeneration;
		try {
			const todo = await safeInvoke("get_rebase_todo", {
				path,
				target,
			});
			if (isCurrent()) this.#show(todo);
		} catch (error) {
			if (isCurrent())
				reportErrorToast(error, "Failed to load commits for rebase");
		}
	}

	#show(todo: RebaseTodo) {
		const branchName = todo.source.ref_name.replace(/^refs\/heads\//, "");
		if (todo.items.length === 0) {
			showToast(
				`Every commit on ${branchName} is already on that branch, so there is nothing to rebase.`,
				"success",
			);
			return;
		}

		this.#clearFocus();
		this.view.onopen();
		this.#previewed = { todo, base: baseOf(todo), branchName };
	}

	close() {
		this.#openGeneration += 1;
		this.#previewed = null;
		this.#clearFocus();
	}

	dismissDetail() {
		this.#detailDismissed = true;
	}

	async focus(oid: string) {
		const path = this.view.repository();
		if (path === null) return;

		const generation = ++this.#focusGeneration;
		if (untrack(() => this.details.detail?.oid) === oid) {
			this.#detailDismissed = false;
			return;
		}

		const isCurrent = () => generation === this.#focusGeneration;
		this.diff.close();
		try {
			const commit = await readCommitDetails({ path, oid });
			if (!isCurrent()) return;

			this.details.show(commit);
			this.#detailDismissed = false;
			void this.diff.reconcile(this.view.options());
		} catch (error) {
			if (!isCurrent()) return;

			this.details.show(null);
			// A file picked while these loaded has no commit left to be read against.
			this.diff.close();
			reportErrorToast(error, "Could not load commit details");
		}
	}

	#clearFocus() {
		this.#focusGeneration += 1;
		this.details.show(null);
		this.diff.reset();
	}

	async start(todoItems: readonly RebaseStep[]) {
		const path = this.view.repository();
		const previewed = this.#previewed;
		if (path === null || previewed === null) return;

		const isCurrent = () =>
			path === this.view.repository() && previewed === this.#previewed;
		try {
			const { kind } = await safeInvoke("start_interactive_rebase", {
				path,
				source: previewed.todo.source,
				baseOid: previewed.todo.base_oid,
				todoItems,
			});
			if (!isCurrent()) return;

			this.close();
			this.view.onrewritten();
			if (kind === "stopped")
				showToast("Rebase stopped. Resolve it in the staging panel", "error");
		} catch (error) {
			if (!isCurrent()) return;

			if (isTrunkError(error) && error.code === "rebase_todo_stale")
				this.close();
			reportErrorToast(error, "Rebase failed");
		}
	}
}

function baseOf({ base_oid, base_branch }: RebaseTodo): RebaseBase {
	if (base_oid === null) return { kind: "root" };
	if (base_branch) return { kind: "branch", name: base_branch };

	return { kind: "commit", oid: base_oid };
}
