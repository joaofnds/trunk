import type { Side, Thread } from "../command-replies.js";
import { type FileKey, pathKey } from "../files/file-status.js";
import type { CommitNavigation } from "../repo/commit-navigation.svelte.js";
import type { CommitSelection } from "../repo/commit-selection.svelte.js";
import {
	type ReviewJump,
	type ReviewSessionManager,
	reviewJumpFor,
} from "./review-session.svelte.js";

interface JumpableDiff {
	jumpToThread(thread: Thread, line: number, side: Side): void;
}

interface ReviewJumpsView {
	readonly navigation: CommitNavigation;
	readonly commit: CommitSelection<unknown>;
	readonly session: ReviewSessionManager;
	readonly openCurrentFile: (path: FileKey) => Promise<void>;
	/** The path of the diff in the center, or null while none is open. */
	readonly openPath: () => string | null;
	/** The view of that diff, or null while its code still loads. */
	readonly diff: () => JumpableDiff | null;
	/** Whether the review `thread` belongs to is on show. */
	readonly reviewShown: (thread: Thread) => boolean;
	/** Leaves review mode, which hides the graph. */
	readonly leaveReview: () => Promise<void>;
}

interface Landing {
	readonly thread: Thread;
	readonly target: ReviewJump;
	readonly isCurrent: () => boolean;
}

/**
 * Goes from a thread of the review to the code it is about, or to its commit.
 *
 * Construct during component initialisation: it lands on the thread once the
 * diff it opened is drawn.
 */
export class ReviewJumps {
	#landing = $state.raw<Landing | null>(null);

	constructor(private readonly view: ReviewJumpsView) {
		$effect(() => this.#land());
	}

	toThread(thread: Thread) {
		const target = reviewJumpFor(thread);
		if (!target) return;

		if (target.commitOid === null) {
			void this.#open(thread, target);
			return;
		}

		void this.view.navigation.select(target.commitOid, {
			open: () => this.#open(thread, target),
			wanted: () => this.#wanted(thread),
			ondropped: () => this.view.session.showPanel(),
		});
	}

	/** Shows `oid` in the graph, which review mode hides. */
	async toCommit(oid: string) {
		const { navigation, commit } = this.view;
		navigation.cancelPress();
		const isCurrent = navigation.intent();
		commit.expect(oid);
		await this.view.leaveReview();
		if (!isCurrent()) return;

		await navigation.goTo(oid);
	}

	async #open(thread: Thread, target: ReviewJump) {
		const path = pathKey(target.path);
		const read =
			target.commitOid === null
				? this.view.openCurrentFile(path)
				: this.view.commit.openFile(path);
		const stillSelected = this.view.navigation.intent();
		const isCurrent = () => stillSelected() && this.#wanted(thread);

		await read;
		if (isCurrent()) this.#landing = { thread, target, isCurrent };
	}

	#wanted(thread: Thread): boolean {
		return (
			this.view.session.state.rightPaneMode === "diff" &&
			this.view.reviewShown(thread)
		);
	}

	#land() {
		const landing = this.#landing;
		const diff = this.view.diff();
		if (landing === null) return;

		const { thread, target, isCurrent } = landing;
		if (!isCurrent() || this.view.openPath() !== target.path) {
			this.#landing = null;
			return;
		}
		if (diff === null) return;

		this.#landing = null;
		requestAnimationFrame(() => {
			if (diff !== this.view.diff() || !isCurrent()) return;

			diff.jumpToThread(thread, target.line, target.side);
		});
	}
}
