import { untrack } from "svelte";
import type {
	DiffRequestOptions,
	RebasePreviewTarget,
	RebaseTodoAction,
} from "../command-arguments.js";
import type {
	CommitDetail,
	RebaseTodo,
	ReviewSnapshots,
	Thread,
} from "../command-replies.js";
import {
	RevisionDetails,
	readCommitDetails,
	readCommitFile,
} from "../diff/revision-details.svelte.js";
import { RevisionDiff } from "../diff/revision-diff.svelte.js";
import { reportErrorToast } from "../error-report.js";
import { textPath } from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import { commentsForView } from "../review/comment-matching.js";
import type { ReviewComposerTarget } from "../review/composer-target.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import { FocusedFile } from "./focused-file.js";

export type RebaseBase =
	| { readonly kind: "branch"; readonly name: string }
	| { readonly kind: "commit"; readonly oid: string }
	| { readonly kind: "root" };

interface PreviewedRebase {
	readonly todo: RebaseTodo;
	readonly base: RebaseBase;
	readonly branchName: string;
}

interface RebasePreviewView {
	readonly repository: () => string | null;
	readonly options: () => DiffRequestOptions;
	readonly onopen: () => void;
	readonly onrewritten: () => void;
}

export class RebasePreview {
	readonly details = new RevisionDetails();
	readonly diff: RevisionDiff<string>;
	readonly focusedFile: FocusedFile;
	#previewed = $state.raw<PreviewedRebase | null>(null);
	#detailDismissed = $state(false);
	#openGeneration = 0;
	#focusGeneration = 0;

	constructor(private readonly view: RebasePreviewView) {
		this.diff = new RevisionDiff({
			repository: view.repository,
			source: () => this.details.detail?.oid ?? null,
			files: () => this.details.files,
			options: view.options,
			read: readCommitFile,
			onError: (error) => reportErrorToast(error, "Could not load the diff"),
		});
		this.focusedFile = new FocusedFile(this);
	}

	get previewed() {
		return this.#previewed;
	}

	get shownDetail(): CommitDetail | null {
		return this.#detailDismissed ? null : this.details.detail;
	}

	get composerTarget(): ReviewComposerTarget | null {
		const commitOid = this.details.detail?.oid;
		if (commitOid === undefined) return null;

		return {
			context: "rebase",
			kind: "commit",
			commitOid,
			filePath: this.diff.path && textPath(this.diff.path),
		};
	}

	commentsIn(threads: readonly Thread[], snapshots: ReviewSnapshots): Thread[] {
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
			if (isCurrent()) {
				reportErrorToast(error, "Could not load the commits to rebase");
			}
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
			void this.diff.reconcile();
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

	async start(todoItems: readonly RebaseTodoAction[]) {
		const path = this.view.repository();
		const previewed = this.#previewed;
		if (path === null || previewed === null) return;

		const isCurrent = () =>
			path === this.view.repository() && previewed === this.#previewed;
		try {
			const outcome = await safeInvoke("start_interactive_rebase", {
				path,
				source: previewed.todo.source,
				baseOid: previewed.todo.base_oid,
				todoItems,
			});
			if (!isCurrent()) return;

			this.close();
			this.view.onrewritten();
			if (outcome.kind === "stopped") {
				showToast("Rebase stopped. Resolve it in the staging panel", "error");
			}
		} catch (error) {
			if (!isCurrent()) return;

			if (error instanceof TrunkError && error.code === "rebase_todo_stale") {
				this.close();
			}
			reportErrorToast(error, "Could not start the rebase");
		}
	}
}

function baseOf({ base_oid, base_branch }: RebaseTodo): RebaseBase {
	if (base_oid === null) return { kind: "root" };

	if (base_branch) return { kind: "branch", name: base_branch };

	return { kind: "commit", oid: base_oid };
}
