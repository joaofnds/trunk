import { onDestroy } from "svelte";
import type { CommitDetail, DiffLine, FileDiff } from "./command-replies.js";
import type { PanelDiffKind } from "./comment-matching.js";
import {
	buildDiffAnchor,
	hunkSelectableIndices,
	resolveSide,
} from "./diff-anchor.js";
import type { DiffComposer } from "./diff-rows.js";
import { takesNewComment } from "./diff-utils.js";
import { reportErrorToast } from "./error-report.js";
import {
	buildFullFileAnchor,
	fileSelectableIndices,
} from "./full-file-anchor.js";
import { safeInvoke } from "./invoke.js";
import {
	type HunkLinePlace,
	type HunkPlace,
	type LineSelection,
	linesBetween,
} from "./line-selection.svelte.js";
import { askToDiscardComment, deleteDraft } from "./review-comment-actions.js";
import {
	createReviewComposerSession,
	type ReviewComposerCapture,
	type ReviewComposerMode,
	type ReviewComposerSession,
	type ReviewComposerTarget,
	reviewComposerTargetsEqual,
} from "./review-editors.svelte.js";
import { showToast } from "./toast.svelte.js";

interface DiffCommentingView {
	readonly selection: LineSelection;
	repoPath(): string;
	kind(): PanelDiffKind;
	/** The commit on show, or null for the user's own changes. */
	commit(): CommitDetail | null;
	compareBaseOid(): string | null;
	/** The path of the file on show, or null when the diff shows several. */
	filePath(): string | null;
	/** The files as the diff shows them now. */
	files(): readonly FileDiff[];
	/** The session the diff's host keeps, for a comment that outlives the
	 *  panel. */
	session(): ReviewComposerSession | undefined;
	/** What the host's session is about. */
	target(): ReviewComposerTarget | undefined;
	/** The review a new comment lands in; null when submitting starts one. */
	reviewId(): string | null;
	/** The composer on the page, null while its row is outside the viewport. */
	composer(): { confirmDiscardIfDirty(): Promise<boolean> } | null;
	/** Reads the whole of a file, or null when it cannot be read. */
	readWhole(path: string): Promise<FileDiff | null>;
	/** Hears that the comment closed. */
	onclosed(): void;
}

/** The lines of a file being commented in the working tree's current version. */
interface CurrentFileLines {
	readonly filePath: string;
	readonly startLine: number;
	readonly endLine: number;
}

/** The comment being written on a diff: what it is about, what opens it and
 *  what closes it. The lines are taken once as it opens, so a diff that
 *  reloads under it moves nothing. Construct during component initialisation. */
export class DiffCommenting {
	readonly #ownSession = createReviewComposerSession();
	/** The commit made of the working tree for a comment to point at. */
	#snapshotOid = $state<string | null>(null);
	#disposed = false;

	readonly session: ReviewComposerSession = $derived.by(
		() => this.view.session() ?? this.#ownSession,
	);

	readonly #target: ReviewComposerTarget = $derived.by(
		() => this.view.target() ?? this.#shownTarget(),
	);

	/** Which way the open comment was opened, or null while none is open on what
	 *  the diff shows. */
	readonly mode: ReviewComposerMode | null = $derived.by(() => {
		const { mode, target } = this.session;
		const elsewhere =
			target !== null && !reviewComposerTargetsEqual(target, this.#target);

		return elsewhere ? null : mode;
	});

	/** The lines the open comment is about, with their code. */
	readonly captured: ReviewComposerCapture | null = $derived(
		this.mode && this.session.captured,
	);

	/** Whether the open comment is on exactly the selected lines. Only then can
	 *  a shift-press stretch it: one on a whole hunk, or on one hunk while the
	 *  selection sits in another, has no selection of its own to grow. */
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

	/** Closes the open comment for good. */
	readonly close = $derived.by(() => {
		const { session } = this;

		return () => {
			session.close();
			if (this.#disposed || session !== this.session) return;

			this.#snapshotOid = null;
			this.view.onclosed();
		};
	});

	/** Finds the commit the comment points at as it is submitted, or null when
	 *  there is none. The working tree and the index are snapshotted only then,
	 *  so opening a comment is instant and cancelling one leaves nothing. */
	readonly resolveCommit = $derived.by(() => {
		const { session } = this;
		const target = session.target ?? this.#target;
		const path = this.view.repoPath();

		return async (): Promise<string | null> => {
			if (target.kind === "commit") return target.commitOid ?? "";

			const kind = target.kind === "staged" ? "index" : "workdir";
			try {
				const oid = await safeInvoke("ensure_review_snapshot", { path, kind });
				if (target.kind === "unstaged" && session === this.session)
					this.#snapshotOid = oid;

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

	/** The commit the diff's lines are in, or "" before one is known. */
	get commitOid(): string {
		const oid =
			this.view.kind() === "unstaged"
				? this.#snapshotOid
				: this.view.commit()?.oid;

		return oid ?? "";
	}

	/** Whether a shift-press on a line stretches the open comment to it. */
	get stretches(): boolean {
		return this.mode === "full-file"
			? !this.captured?.wholeFile
			: this.#followsSelection;
	}

	/** The lines a comment on a file opened whole is about, which the backend
	 *  reads out of the file as it is submitted. */
	get currentFileLines(): CurrentFileLines | undefined {
		if (this.view.kind() !== "current_file" || this.mode !== "full-file")
			return undefined;
		if (!this.captured) return undefined;

		const { file_path, start_line, end_line } = this.captured.anchor;
		return { filePath: file_path, startLine: start_line, endLine: end_line };
	}

	/** Where the open comment's card goes in the diff. */
	get place(): DiffComposer["place"] | null {
		if (!this.captured) return null;

		const { anchor, wholeFile = false } = this.captured;
		return {
			path: anchor.file_path,
			side: anchor.side,
			startLine: anchor.start_line,
			endLine: anchor.end_line,
			wholeFile,
		};
	}

	/** Whether a comment can be left on these lines of a file, which a removed
	 *  line of the working tree has no version to point at for. */
	takesLines(file: FileDiff, lines: DiffLine[]): boolean {
		return (
			this.view.kind() !== "unstaged" ||
			resolveSide(file.status, lines) !== "Old"
		);
	}

	/** Opens a comment on lines of a hunk. */
	async openOnLines(
		{ path, hunkIndex }: HunkPlace,
		lines: ReadonlySet<number>,
	): Promise<void> {
		const file = this.#fileAt(path);
		const hunk = file?.hunks[hunkIndex];
		const merge = (this.view.commit()?.parent_oids.length ?? 0) > 1;
		if (!file || !hunk || merge || lines.size === 0) return;

		const chosen = [...lines].map((i) => hunk.lines[i]);
		if (!this.takesLines(file, chosen)) {
			refuseRemovedLines();
			return;
		}

		await this.#replace((session, reviewId, target) =>
			session.openDiff(
				buildDiffAnchor("", file, hunkIndex, lines),
				reviewId,
				target,
			),
		);
	}

	/** Opens a comment on every change of a hunk. */
	async openOnHunk(place: HunkPlace): Promise<void> {
		const hunk = this.#fileAt(place.path)?.hunks[place.hunkIndex];
		if (hunk) await this.openOnLines(place, hunkSelectableIndices(hunk));
	}

	/** Opens a comment on lines of a file shown whole. */
	async openInWholeFile(
		path: string,
		lines: ReadonlySet<number>,
	): Promise<void> {
		const file = this.#fileAt(path);
		if (file && lines.size > 0) await this.#openWhole(file, lines, false);
	}

	/** Opens a comment on the whole file on show. */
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

		await this.#openWhole(file, lines, true);
	}

	/** Runs a comment on selected lines from the line it started on to the
	 *  pressed one, keeping its text, or says there is none to stretch. */
	stretchTo(place: HunkLinePlace): boolean {
		const { selection } = this.view;
		const file = this.#fileAt(place.path);
		if (
			!file ||
			!this.#followsSelection ||
			this.session.submitting ||
			!selection.isIn(place) ||
			selection.anchor === null
		)
			return false;

		const range = linesBetween(
			selection.anchor,
			place.lineIndex,
			place.lines,
			(line) => takesNewComment(this.view.kind(), line),
		);
		selection.replace(range);
		this.session.openDiff(
			buildDiffAnchor("", file, place.hunkIndex, range),
			this.view.reviewId(),
			this.#target,
		);

		return true;
	}

	/** Moves an open comment on a file shown whole to the lines now selected
	 *  there, keeping its text. */
	stretchInWholeFile(path: string, lines: ReadonlySet<number>): void {
		const file = this.#fileAt(path);
		if (
			!file ||
			this.mode !== "full-file" ||
			this.session.filePath !== path ||
			this.session.submitting
		)
			return;

		this.session.openFullFile(
			path,
			buildFullFileAnchor(this.commitOid, file, lines),
			this.view.reviewId(),
			this.#target,
		);
	}

	/** Closes the comment being written to make room for another. False when the
	 *  user keeps it, or when what is on show changed while they were asked. */
	async leave(): Promise<boolean> {
		const { session } = this;
		if (session.submitting) return false;
		if (session.mode === null) return true;

		const isCurrent = this.#watch();
		const composer = this.view.composer();
		if (composer) {
			if (!(await composer.confirmDiscardIfDirty()) || !isCurrent())
				return false;
		} else if (
			session.draft.valid &&
			!(await this.#discardOffPage(session, isCurrent))
		)
			return false;

		session.close();

		return true;
	}

	/** Discards the text of a comment whose card is not on the page to ask for
	 *  itself. */
	async #discardOffPage(
		session: ReviewComposerSession,
		isCurrent: () => boolean,
	): Promise<boolean> {
		const { revision } = session.draft;
		const path = this.view.repoPath();
		const untouched = () => isCurrent() && session.draft.revision === revision;

		if (!(await askToDiscardComment()) || !untouched()) return false;

		await session.settleAutosave();
		if (!untouched()) return false;

		await deleteDraft(path).catch((error) =>
			reportErrorToast(error, "Discard draft failed"),
		);

		return untouched();
	}

	#openWhole(
		file: FileDiff,
		lines: ReadonlySet<number>,
		wholeFile: boolean,
	): Promise<void> {
		return this.#replace((session, reviewId, target) =>
			session.openFullFile(
				file.path,
				{ ...buildFullFileAnchor(this.commitOid, file, lines), wholeFile },
				reviewId,
				target,
			),
		);
	}

	/** Opens a comment in place of the one being written, once the user lets
	 *  that one go. */
	async #replace(
		open: (
			session: ReviewComposerSession,
			reviewId: string | null,
			target: ReviewComposerTarget,
		) => void,
	): Promise<void> {
		const { session } = this;
		const target = this.#target;
		const reviewId = this.view.reviewId();
		const isCurrent = this.#watch();
		if ((await this.leave()) && isCurrent()) open(session, reviewId, target);
	}

	/** Says whether what a comment would be about has stayed the same since. */
	#watch(): () => boolean {
		const { session } = this;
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
		const kind = this.view.kind();
		const filePath = this.view.filePath();
		if (kind !== "commit")
			return {
				context: "normal",
				kind,
				commitOid: null,
				compareBaseOid: null,
				filePath,
			};

		return {
			context: "normal",
			kind,
			commitOid: this.view.commit()?.oid ?? null,
			compareBaseOid: this.view.compareBaseOid(),
			filePath,
		};
	}
}

function refuseRemovedLines(): void {
	showToast("Commenting on removed lines isn't supported yet", "error");
}
