import { onDestroy } from "svelte";
import type {
	CommitDetail,
	DiffLine,
	FileDiff,
	ReviewId,
} from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import { safeInvoke } from "../invoke.js";
import type { ComposerPlace } from "../review/composer-place.js";
import {
	buildDiffAnchor,
	hunkSelectableIndices,
	resolveSide,
} from "../review/diff-anchor.js";
import {
	buildFullFileAnchor,
	fileSelectableIndices,
} from "../review/full-file-anchor.js";
import {
	askToDiscardComment,
	type CurrentFileLines,
	deleteDraft,
} from "../review/review-comment-actions.js";
import {
	diffComposerTarget,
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
	files(): readonly FileDiff[];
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
	#snapshotOid = $state<string | null>(null);
	#disposed = false;

	readonly session: ReviewComposerSession = $derived.by(
		() => this.view.session() ?? this.#ownSession,
	);

	readonly #target: ReviewComposerTarget = $derived.by(
		() => this.view.target() ?? this.#shownTarget(),
	);

	readonly mode: ReviewComposerMode | null = $derived.by(() => {
		const { mode, target } = this.session;
		const elsewhere =
			target !== null && !reviewComposerTargetsEqual(target, this.#target);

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
		const about = this.mode === "diff" ? this.captured?.anchor : undefined;
		if (!about || !shown || anchor === null || lines.size === 0) return false;
		if (shown.path !== about.file_path) return false;

		const selected = buildDiffAnchor(
			"",
			shown.file,
			shown.hunkIndex,
			lines,
		).anchor;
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

			this.#snapshotOid = null;
			this.view.onclosed();
		};
	});

	/** The working tree and the index are snapshotted only as the comment is
	 *  submitted, so opening one is instant and cancelling it leaves nothing. */
	readonly resolveCommit = $derived.by(() => {
		const session = this.session;
		const target = session.target ?? this.#target;
		const path = this.view.repoPath();

		return async (): Promise<string | null> => {
			if (target.kind === "commit") return target.commitOid ?? "";

			const kind = target.kind === "staged" ? "index" : "workdir";
			try {
				const oid = await safeInvoke("ensure_review_snapshot", { path, kind });
				if (target.kind === "unstaged" && session === this.session) {
					this.#snapshotOid = oid;
				}

				return oid;
			} catch (error) {
				reportErrorToast(error, "Failed to snapshot changes");
				return null;
			}
		};
	});

	constructor(private readonly view: DiffCommentingView) {
		onDestroy(() => {
			this.#disposed = true;
		});
	}

	get #commitOid(): string {
		const oid =
			this.view.kind() === "unstaged"
				? this.#snapshotOid
				: this.view.commit()?.oid;

		return oid ?? "";
	}

	get stretches(): boolean {
		return this.mode === "full-file"
			? this.captured?.wholeFile !== true
			: this.#followsSelection;
	}

	get currentFileLines(): CurrentFileLines | undefined {
		if (this.view.kind() !== "current_file" || this.mode !== "full-file") {
			return undefined;
		}
		if (!this.captured) return undefined;

		const { file_path, start_line, end_line } = this.captured.anchor;
		return { filePath: file_path, startLine: start_line, endLine: end_line };
	}

	get place(): ComposerPlace | null {
		if (!this.captured) return null;

		const { anchor, wholeFile } = this.captured;
		return {
			path: anchor.file_path,
			side: anchor.side,
			startLine: anchor.start_line,
			endLine: anchor.end_line,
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
		{ path, hunkIndex }: HunkPlace,
		lines: ReadonlySet<number>,
	): Promise<void> {
		const file = this.#fileAt(path);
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
				{ ...buildDiffAnchor("", file, hunkIndex, lines), wholeFile: false },
				reviewId,
				target,
			),
		);
	}

	async openOnHunk(place: HunkPlace): Promise<void> {
		const hunk = this.#fileAt(place.path)?.hunks[place.hunkIndex];
		if (hunk) await this.openOnLines(place, hunkSelectableIndices(hunk));
	}

	async openInWholeFile(
		path: string,
		lines: ReadonlySet<number>,
	): Promise<void> {
		const file = this.#fileAt(path);
		if (!file || lines.size === 0) return;

		await this.#openFullFile(path, {
			...buildFullFileAnchor(this.#commitOid, file, lines),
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
			...buildFullFileAnchor(this.#commitOid, file, lines),
			wholeFile: true,
		});
	}

	stretchTo(place: HunkLinePlace): boolean {
		const selection = this.view.selection;
		const file = this.#fileAt(place.path);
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
		this.session.openDiff(
			{
				...buildDiffAnchor("", file, place.hunkIndex, range),
				wholeFile: false,
			},
			this.view.reviewId(),
			this.#target,
		);

		return true;
	}

	stretchInWholeFile(path: string, lines: ReadonlySet<number>): void {
		const file = this.#fileAt(path);
		if (
			!file ||
			this.mode !== "full-file" ||
			this.session.filePath !== path ||
			this.session.submitting
		) {
			return;
		}

		this.session.openFullFile(
			path,
			{
				...buildFullFileAnchor(this.#commitOid, file, lines),
				wholeFile: false,
			},
			this.view.reviewId(),
			this.#target,
		);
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
		const target = this.#target;
		const reviewId = this.view.reviewId();
		const isCurrent = this.#watch();
		const left = await this.leave();
		if (left && isCurrent()) open(session, reviewId, target);
	}

	#watch(): () => boolean {
		const session = this.session;
		const target = this.#target;
		const reviewId = this.view.reviewId();

		return () =>
			session === this.session &&
			reviewComposerTargetsEqual(target, this.#target) &&
			reviewId === this.view.reviewId();
	}

	#fileAt(path: string): FileDiff | undefined {
		return this.view.files().find((file) => file.path === path);
	}

	#shownTarget(): ReviewComposerTarget {
		return diffComposerTarget({
			kind: this.view.kind(),
			commitOid: this.view.commit()?.oid ?? null,
			filePath: this.view.filePath(),
		});
	}
}

function refuseRemovedLines(): void {
	showToast("Commenting on removed lines isn't supported yet", "error");
}
