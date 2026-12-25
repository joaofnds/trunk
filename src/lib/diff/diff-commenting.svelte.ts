import { onDestroy } from "svelte";
import type {
	CommitDetail,
	DiffLine,
	FileDiff,
	ReviewId,
} from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { ComposerPlace } from "../review/composer-place.js";
import {
	captureDiffLines,
	hunkSelectableIndices,
	resolveSide,
} from "../review/diff-anchor.js";
import {
	captureFullFileLines,
	fileSelectableIndices,
} from "../review/full-file-anchor.js";
import {
	askToDiscardComment,
	deleteDraft,
} from "../review/review-comment-actions.js";
import {
	type ReviewComposerCapture,
	type ReviewComposerMode,
	ReviewComposerSession,
	type ReviewComposerTarget,
	reviewComposerTargetsEqual,
} from "../review/review-composer.svelte.js";
import { showToast } from "../toast.svelte.js";
import { takesNewComment } from "./diff-line.js";
import {
	type HunkLinePlace,
	type HunkPlace,
	type LineSelection,
	linesBetween,
} from "./line-selection.svelte.js";

interface DiffCommentingView {
	readonly selection: LineSelection;
	repoPath(): string;
	kind(): PanelDiffKind;
	commit(): CommitDetail | null;
	filePath(): string | null;
	file(): FileDiff | null;
	session(): ReviewComposerSession | undefined;
	target(): ReviewComposerTarget | null;
	reviewId(): ReviewId | null;
	readWhole(path: string): Promise<FileDiff | null>;
	onclosed(): void;
}

/** The lines are taken once as the comment opens, so a diff that reloads
 *  under it moves nothing. */
export class DiffCommenting {
	readonly #ownSession = new ReviewComposerSession();
	#disposed = false;

	readonly session: ReviewComposerSession = $derived.by(
		() => this.view.session() ?? this.#ownSession,
	);

	readonly mode: ReviewComposerMode | null = $derived.by(() => {
		const { mode, target } = this.session;
		const elsewhere =
			target !== null &&
			!reviewComposerTargetsEqual(target, this.view.target());

		return elsewhere ? null : mode;
	});

	readonly captured: ReviewComposerCapture | null = $derived(
		this.mode && this.session.captured,
	);

	/** Only then can a shift-press stretch it: a comment on a whole hunk, or
	 *  on one hunk while the selection sits in another, has no selection of
	 *  its own to grow. */
	readonly #followsSelection = $derived.by(() => {
		const { shown, lines, anchor } = this.view.selection;
		const about = this.mode === "diff" ? this.captured?.lines : undefined;
		if (!about || !shown || anchor === null || lines.size === 0) return false;
		if (shown.path !== about.file_path) return false;

		const selected = captureDiffLines(shown.file, shown.hunkIndex, lines).lines;
		return (
			selected.side === about.side &&
			selected.start_line === about.start_line &&
			selected.end_line === about.end_line
		);
	});

	readonly close = $derived.by(() => {
		const session = this.session;

		return () => {
			session.close();
			if (this.#disposed || session !== this.session) return;

			this.view.onclosed();
		};
	});

	constructor(private readonly view: DiffCommentingView) {
		onDestroy(() => {
			this.#disposed = true;
		});
	}

	get stretches(): boolean {
		return this.mode === "full-file"
			? this.captured?.wholeFile !== true
			: this.#followsSelection;
	}

	get place(): ComposerPlace | null {
		if (!this.captured) return null;

		const { lines, wholeFile } = this.captured;
		return {
			path: lines.file_path,
			side: lines.side,
			startLine: lines.start_line,
			endLine: lines.end_line,
			wholeFile,
		};
	}

	takesLines(file: FileDiff, lines: readonly DiffLine[]): boolean {
		return (
			this.view.kind() !== "unstaged" ||
			resolveSide(file.status, lines) !== "Old"
		);
	}

	async openOnLines(
		{ hunkIndex }: HunkPlace,
		lines: ReadonlySet<number>,
	): Promise<void> {
		const file = this.view.file();
		const hunk = file?.hunks[hunkIndex];
		const merge = (this.view.commit()?.parent_oids.length ?? 0) > 1;
		if (!file || !hunk || merge || lines.size === 0) return;

		const chosen = Array.from(lines).map((i) => hunk.lines[i]);
		if (!this.takesLines(file, chosen)) {
			refuseRemovedLines();
			return;
		}

		await this.#replace((session, reviewId, target) =>
			session.openDiff(
				{ ...captureDiffLines(file, hunkIndex, lines), wholeFile: false },
				reviewId,
				target,
			),
		);
	}

	async openOnHunk(place: HunkPlace): Promise<void> {
		const hunk = this.view.file()?.hunks[place.hunkIndex];
		if (hunk) await this.openOnLines(place, hunkSelectableIndices(hunk));
	}

	async openInWholeFile(
		path: string,
		lines: ReadonlySet<number>,
	): Promise<void> {
		const file = this.view.file();
		if (!file || lines.size === 0) return;

		await this.#openFullFile(path, {
			...captureFullFileLines(file, lines),
			wholeFile: false,
		});
	}

	async openOnFile(): Promise<void> {
		const path = this.view.filePath();
		if (path === null) return;

		const isCurrent = this.#watch();
		const file = await this.view.readWhole(path);
		if (!file || path !== this.view.filePath() || !isCurrent()) return;

		const lines = fileSelectableIndices(file);
		if (lines.size === 0) {
			refuseRemovedLines();
			return;
		}

		await this.#openFullFile(file.path, {
			...captureFullFileLines(file, lines),
			wholeFile: true,
		});
	}

	stretchTo(place: HunkLinePlace): boolean {
		const selection = this.view.selection;
		const file = this.view.file();
		if (
			!file ||
			!this.#followsSelection ||
			this.session.submitting ||
			!selection.isIn(place) ||
			selection.anchor === null
		) {
			return false;
		}

		const range = linesBetween(
			selection.anchor,
			place.lineIndex,
			place.lines,
			(line) => takesNewComment(this.view.kind(), line),
		);
		selection.replace(range);
		this.session.recapture({
			...captureDiffLines(file, place.hunkIndex, range),
			wholeFile: false,
		});

		return true;
	}

	stretchInWholeFile(path: string, lines: ReadonlySet<number>): void {
		const file = this.view.file();
		if (
			!file ||
			this.mode !== "full-file" ||
			this.session.filePath !== path ||
			this.session.submitting
		) {
			return;
		}

		this.session.recapture({
			...captureFullFileLines(file, lines),
			wholeFile: false,
		});
	}

	async leave(): Promise<boolean> {
		const session = this.session;
		if (session.submitting) return false;
		if (session.mode === null) return true;

		if (session.draft.valid) {
			const discarded = await this.#discard(session);
			if (!discarded) return false;
		}

		session.close();
		return true;
	}

	async #discard(session: ReviewComposerSession): Promise<boolean> {
		const revision = session.draft.revision;
		const isCurrent = this.#watch();
		const path = this.view.repoPath();

		const agreed = await askToDiscardComment();
		if (!agreed || !isCurrent() || session.draft.revision !== revision) {
			return false;
		}

		const discarded = await session.discardSaved(() => deleteDraft(path));
		return discarded && isCurrent();
	}

	#openFullFile(path: string, captured: ReviewComposerCapture): Promise<void> {
		return this.#replace((session, reviewId, target) =>
			session.openFullFile(path, captured, reviewId, target),
		);
	}

	async #replace(
		open: (
			session: ReviewComposerSession,
			reviewId: ReviewId | null,
			target: ReviewComposerTarget,
		) => void,
	): Promise<void> {
		const session = this.session;
		const target = this.view.target();
		if (target === null) return;

		const reviewId = this.view.reviewId();
		const isCurrent = this.#watch();
		const left = await this.leave();
		if (left && isCurrent()) open(session, reviewId, target);
	}

	#watch(): () => boolean {
		const session = this.session;
		const target = this.view.target();
		const reviewId = this.view.reviewId();

		return () =>
			session === this.session &&
			reviewComposerTargetsEqual(target, this.view.target()) &&
			reviewId === this.view.reviewId();
	}
}

function refuseRemovedLines(): void {
	showToast("Commenting on removed lines isn't supported yet", "error");
}
