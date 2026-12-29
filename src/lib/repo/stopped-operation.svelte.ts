import type {
	Operation,
	OperationCommit,
	Outcome,
} from "../command-replies.js";
import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import { type CouldNot, reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { showToast } from "../toast.svelte.js";

type OperationStep = "continue" | "skip" | "abort";

export type OperationInATerminal = "bisect" | "apply_mailbox";
type AbortableOperation = Exclude<Operation["kind"], OperationInATerminal>;

interface Abort {
	readonly command:
		| "merge_abort"
		| "rebase_abort"
		| "cherry_pick_abort"
		| "revert_abort";
	readonly question: string;
	readonly title: string;
	readonly done: string;
}

const ABORTS: Record<AbortableOperation, Abort> = {
	merge: {
		command: "merge_abort",
		question:
			"Abort merge? This will discard all merge progress and return to the previous state. This cannot be undone.",
		title: "Abort Merge",
		done: "Merge aborted",
	},
	rebase: {
		command: "rebase_abort",
		question:
			"Abort rebase? This will discard all rebase progress and any uncommitted changes, and return to the previous state. This cannot be undone.",
		title: "Abort Rebase",
		done: "Rebase aborted",
	},
	cherry_pick: {
		command: "cherry_pick_abort",
		question:
			"Abort cherry-pick? This will discard the in-progress cherry-pick and return to the previous state. This cannot be undone.",
		title: "Abort Cherry-pick",
		done: "Cherry-pick aborted",
	},
	revert: {
		command: "revert_abort",
		question:
			"Abort revert? This will discard the in-progress revert and return to the previous state. This cannot be undone.",
		title: "Abort Revert",
		done: "Revert aborted",
	},
};

interface Continuation {
	readonly command: "cherry_pick_continue" | "revert_continue";
	readonly noun: string;
	readonly done: string;
	readonly title: string;
}

const MERGE_CONTINUATION = {
	title: "Merge Commit Message",
	done: "Merge completed",
};

const CONTINUATIONS: Record<"cherry_pick" | "revert", Continuation> = {
	cherry_pick: {
		command: "cherry_pick_continue",
		noun: "cherry-pick",
		done: "Cherry-pick completed",
		title: "Cherry-pick Commit Message",
	},
	revert: {
		command: "revert_continue",
		noun: "revert",
		done: "Revert completed",
		title: "Revert Commit Message",
	},
};

function tellOfALandedRebase(outcome: Outcome): void {
	if (outcome.kind === "stopped") return;

	showToast("Rebase completed", "success");
}

interface RebaseSkip {
	/** Null where the rebase stopped with none left to apply. */
	readonly commit: OperationCommit | null;
	readonly discardsEdits: boolean;
}

function discardQuestion(commit: OperationCommit | null): string {
	if (commit === null) {
		return "Skip to the next step? This will discard your uncommitted changes. This cannot be undone.";
	}

	return `Skip "${forDisplay(commit.summary)}"? This will also discard your unstaged changes. This cannot be undone.`;
}

function tellOfASkip(commit: OperationCommit | null, outcome: Outcome): void {
	if (commit === null) {
		tellOfALandedRebase(outcome);
		return;
	}

	const skipped = `"${forDisplay(commit.summary)}"`;
	showToast(
		outcome.kind === "stopped"
			? `Skipped ${skipped}`
			: `Rebase completed without ${skipped}`,
		"success",
	);
}

interface StoppedOperationView {
	/** Answers null when the user cancels, which commits nothing and leaves the
	 *  operation to go back to. */
	readonly openMessageEditor: OpenMessageEditor;
	onsettled(): unknown;
}

export class StoppedOperation {
	#running = $state<OperationStep | null>(null);

	constructor(
		private readonly repo: string,
		private readonly view: StoppedOperationView,
	) {}

	isRunning(step: OperationStep): boolean {
		return this.#running === step;
	}

	isHeld(step: OperationStep): boolean {
		return this.#running !== null && this.#running !== step;
	}

	continueMerge(): Promise<void> {
		return this.#run("continue", "Could not commit the merge", async () => {
			const message = await this.#askMessage(MERGE_CONTINUATION.title);
			if (message === null) return;

			await safeInvoke("merge_continue", { path: this.repo, message });
			showToast(MERGE_CONTINUATION.done, "success");
		});
	}

	continueRebase(message: string): Promise<void> {
		return this.#run("continue", "Could not continue the rebase", async () => {
			const outcome = await safeInvoke("rebase_continue", {
				path: this.repo,
				message: message || null,
			});
			tellOfALandedRebase(outcome);
		});
	}

	continuePick(kind: keyof typeof CONTINUATIONS): Promise<void> {
		return this.#run("continue", "Could not continue", () =>
			this.#conclude(CONTINUATIONS[kind]),
		);
	}

	async skip({ commit, discardsEdits }: RebaseSkip): Promise<void> {
		if (discardsEdits) {
			const agreed = await ask(discardQuestion(commit), {
				title: "Skip",
				kind: "warning",
				okLabel: "Skip",
			});
			if (!agreed) return;
		}

		await this.#run("skip", "Could not skip", async () => {
			const outcome = await safeInvoke("rebase_skip", { path: this.repo });
			tellOfASkip(commit, outcome);
		});
	}

	async abort(kind: AbortableOperation): Promise<void> {
		const { command, question, title, done } = ABORTS[kind];
		const agreed = await ask(question, {
			title,
			kind: "warning",
			okLabel: title,
		});
		if (!agreed) return;

		await this.#run("abort", "Could not abort", async () => {
			await safeInvoke(command, { path: this.repo });
			showToast(done, "success");
		});
	}

	/** Asks git to end it first, since a resolution that left nothing to commit
	 *  ends with no message, and only one that changed something needs one. */
	async #conclude(continuation: Continuation): Promise<void> {
		const { command, noun, done, title } = continuation;
		let conclusion = await safeInvoke(command, {
			path: this.repo,
			message: null,
		});
		if (conclusion.kind === "needs_message") {
			const message = await this.#askMessage(title);
			if (message === null) return;

			conclusion = await safeInvoke(command, { path: this.repo, message });
		}

		// The banner then names the next commit of the sequence, with its conflicted
		// files below.
		if (conclusion.kind === "stopped") return;

		showToast(
			conclusion.kind === "skipped"
				? `Nothing was left to commit, so the ${noun} skipped that commit.`
				: done,
			"success",
		);
	}

	async #askMessage(title: string): Promise<string | null> {
		const suggested = await safeInvoke("get_merge_message", {
			path: this.repo,
		});
		return this.view.openMessageEditor({ title, message: suggested ?? "" });
	}

	async #run(
		step: OperationStep,
		failure: CouldNot,
		work: () => Promise<unknown>,
	): Promise<void> {
		this.#running = step;
		try {
			await work();
		} catch (error) {
			reportErrorToast(error, failure);
		} finally {
			this.#running = null;
			await this.view.onsettled();
		}
	}
}
