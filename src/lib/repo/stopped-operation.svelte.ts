import type { OperationType } from "../command-replies.js";
import { ask } from "../dialog.js";
import { reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { showToast } from "../toast.svelte.js";

type OperationStep = "continue" | "skip" | "abort";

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

const ABORTS: Record<Exclude<OperationType, "None">, Abort> = {
	Merge: {
		command: "merge_abort",
		question:
			"Abort merge? This will discard all merge progress and return to the previous state.",
		title: "Abort Merge",
		done: "Merge aborted",
	},
	Rebase: {
		command: "rebase_abort",
		question: "Abort rebase? This will return to the pre-rebase state.",
		title: "Abort Rebase",
		done: "Rebase aborted",
	},
	CherryPick: {
		command: "cherry_pick_abort",
		question:
			"Abort cherry-pick? This will discard the in-progress cherry-pick and return to the previous state.",
		title: "Abort Cherry-pick",
		done: "Cherry-pick aborted",
	},
	Revert: {
		command: "revert_abort",
		question:
			"Abort revert? This will discard the in-progress revert and return to the previous state.",
		title: "Abort Revert",
		done: "Revert aborted",
	},
};

interface Continuation {
	readonly command: "cherry_pick_continue" | "revert_continue";
	/** The operation as a sentence names it. */
	readonly noun: string;
	readonly done: string;
	readonly editorTitle: string;
}

const CONTINUATIONS: Record<"CherryPick" | "Revert", Continuation> = {
	CherryPick: {
		command: "cherry_pick_continue",
		noun: "cherry-pick",
		done: "Cherry-pick completed",
		editorTitle: "Cherry-pick commit message",
	},
	Revert: {
		command: "revert_continue",
		noun: "revert",
		done: "Revert completed",
		editorTitle: "Revert commit message",
	},
};

interface StoppedOperationView {
	/** Asks for the message of the commit that ends the operation, or answers
	 *  null when the user cancels, which commits nothing and leaves the
	 *  operation to go back to. */
	readonly openMessageEditor: OpenMessageEditor;
	/** A step ended, whether or not git took it. */
	onsettled(): unknown;
}

/** The ways out of an operation git stopped in, one step at a time. */
export class StoppedOperation {
	#running = $state<OperationStep | null>(null);

	constructor(
		private readonly repo: string,
		private readonly view: StoppedOperationView,
	) {}

	isRunning(step: OperationStep): boolean {
		return this.#running === step;
	}

	/** Whether another step is running, which `step` waits for. */
	isHeld(step: OperationStep): boolean {
		return this.#running !== null && this.#running !== step;
	}

	continueMerge(): Promise<void> {
		return this.#run("continue", "Merge commit failed", async () => {
			const message = await this.#askMessage("Merge commit message");
			if (message === null) return;

			await safeInvoke("merge_continue", { path: this.repo, message });
			showToast("Merge completed", "success");
		});
	}

	/** Continues with the message the user left in the form, or with git's own
	 *  when they emptied it. */
	continueRebase(message: string): Promise<void> {
		return this.#run("continue", "Rebase continue failed", () =>
			safeInvoke("rebase_continue", {
				path: this.repo,
				message: message || null,
			}),
		);
	}

	continuePick(type: keyof typeof CONTINUATIONS): Promise<void> {
		return this.#run("continue", "Continue failed", () =>
			this.#conclude(CONTINUATIONS[type]),
		);
	}

	skipRebase(): Promise<void> {
		return this.#run("skip", "Skip failed", () =>
			safeInvoke("rebase_skip", { path: this.repo }),
		);
	}

	async abort(type: keyof typeof ABORTS): Promise<void> {
		const { command, question, title, done } = ABORTS[type];
		const agreed = await ask(question, {
			title,
			kind: "warning",
			okLabel: title,
		});
		if (!agreed) return;

		await this.#run("abort", "Abort failed", async () => {
			await safeInvoke(command, { path: this.repo });
			showToast(done, "success");
		});
	}

	/** Asks git to end it first, since a resolution that left nothing to commit
	 *  ends with no message, and only one that changed something needs one. */
	async #conclude(continuation: Continuation): Promise<void> {
		const { command, noun, done, editorTitle } = continuation;
		try {
			let conclusion = await safeInvoke(command, {
				path: this.repo,
				message: null,
			});
			if (conclusion === "needs_message") {
				const message = await this.#askMessage(editorTitle);
				if (message === null) return;

				conclusion = await safeInvoke(command, { path: this.repo, message });
			}
			showToast(
				conclusion === "skipped"
					? `Nothing was left to commit, so the ${noun} skipped that commit.`
					: done,
				"success",
			);
		} catch (e) {
			// The commit landed and git stopped on the next one of the sequence,
			// which the banner then names, with its conflicted files below.
			if (!isTrunkError(e) || e.code !== "conflict_state") throw e;
		}
	}

	async #askMessage(title: string): Promise<string | null> {
		const suggested = await safeInvoke("get_merge_message", {
			path: this.repo,
		});
		return this.view.openMessageEditor({ title, message: suggested ?? "" });
	}

	async #run(
		step: OperationStep,
		failure: string,
		work: () => Promise<unknown>,
	): Promise<void> {
		this.#running = step;
		try {
			await work();
		} catch (e) {
			reportErrorToast(e, failure);
		} finally {
			this.#running = null;
			await this.view.onsettled();
		}
	}
}
