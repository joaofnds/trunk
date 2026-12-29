import type { Side, Thread } from "../command-replies.js";
import { pathKey } from "../files/file-status.js";
import { type ReviewJump, reviewJumpFor } from "../review/review-jump.js";
import type { ReviewSession } from "../review/review-session.svelte.js";
import type { Scheduler } from "../scheduler.js";
import type { OpenFiles } from "./open-files.svelte.js";

interface JumpableDiff {
	jumpToThread(thread: Thread, line: number, side: Side): void;
}

interface ReviewJumpsView {
	readonly files: OpenFiles;
	readonly session: ReviewSession;
	readonly diff: () => JumpableDiff | null;
	readonly reviewShown: (thread: Thread) => boolean;
	readonly leaveReview: () => void;
}

interface Landing {
	readonly thread: Thread;
	readonly target: ReviewJump;
	readonly isCurrent: () => boolean;
}

export class ReviewJumps {
	#landing = $state.raw<Landing | null>(null);

	constructor(
		private readonly scheduler: Scheduler,
		private readonly view: ReviewJumpsView,
	) {
		$effect(() => this.#land());
	}

	toThread(thread: Thread) {
		const target = reviewJumpFor(thread);
		if (!target) return;

		if (target.commitOid === null) {
			void this.#open(thread, target);
			return;
		}

		void this.view.files.navigation.select(target.commitOid, {
			open: () => this.#open(thread, target),
			wanted: () => this.#wanted(thread),
			ondropped: () => this.view.session.showPanel(),
		});
	}

	async toCommit(oid: string) {
		const { navigation, commit } = this.view.files;

		navigation.cancelPress();
		commit.expect(oid);
		this.view.leaveReview();
		await navigation.goTo(oid);
	}

	async #open(thread: Thread, target: ReviewJump) {
		const files = this.view.files;
		const path = pathKey(target.path);
		const read =
			target.commitOid === null
				? files.current(path)
				: files.commit.openFile(path);
		const stillSelected = files.navigation.watchForRequests();
		const isCurrent = () => stillSelected() && this.#wanted(thread);

		await read;
		if (isCurrent()) this.#landing = { thread, target, isCurrent };
	}

	#wanted(thread: Thread): boolean {
		return this.view.session.shows !== "panel" && this.view.reviewShown(thread);
	}

	#land() {
		const landing = this.#landing;
		const diff = this.view.diff();
		if (landing === null) return;

		const { thread, target, isCurrent } = landing;
		if (!isCurrent() || this.view.files.diffs.path !== pathKey(target.path)) {
			this.#landing = null;
			return;
		}

		if (diff === null) return;

		this.#landing = null;
		this.scheduler.requestFrame(() => {
			if (diff !== this.view.diff() || !isCurrent()) return;

			diff.jumpToThread(thread, target.line, target.side);
		});
	}
}
