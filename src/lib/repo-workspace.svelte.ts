import {
	type Component,
	type ComponentProps,
	onDestroy,
	tick,
	untrack,
} from "svelte";
import { fromStore } from "svelte/store";
import type CommitDetail from "../components/CommitDetail.svelte";
import type FileVersionView from "../components/FileVersionView.svelte";
import type InteractiveRebase from "../components/InteractiveRebase.svelte";
import type { repoPanels } from "../components/repo-panels.js";
import type StagingPanel from "../components/StagingPanel.svelte";
import { CenterView, type FindRoute } from "./center-view.svelte.js";
import { CoalescedTask } from "./coalesced-task.js";
import type { DiffRequestOptions } from "./command-arguments.js";
import type { GraphResponse, Side, Thread } from "./command-replies.js";
import { CommitFormSession } from "./commit-form-session.svelte.js";
import { CommitHashLookups } from "./commit-hash-lookups.js";
import { CommitNavigation } from "./commit-navigation.svelte.js";
import { CommitSelection } from "./commit-selection.svelte.js";
import { Comparison } from "./comparison.svelte.js";
import type { DiffPreferences } from "./diff-preferences.svelte.js";
import type { ReadingAnchor } from "./diff-reading-place.svelte.js";
import { DirtyCounts } from "./dirty-counts.svelte.js";
import { keepDraftsThroughUpdate } from "./drafts-for-update.js";
import type { FinderPurpose } from "./file-finder.js";
import { FileFinderRequest } from "./file-finder-request.svelte.js";
import { GitFileHistories } from "./file-history.js";
import { FileHistoryVisit } from "./file-history-visit.svelte.js";
import { FileOpening } from "./file-opening.js";
import { GitFileVersions, VersionRead } from "./file-version.svelte.js";
import { FindRequest } from "./find-request.svelte.js";
import type { GraphPlace } from "./graph-scroller.svelte.js";
import type { PressTarget } from "./history-press.svelte.js";
import { safeInvoke } from "./invoke.js";
import { LiveFileDiff } from "./live-file-diff.svelte.js";
import type { MergePicksStore } from "./merge-picks.js";
import { OpenDiffs } from "./open-diffs.svelte.js";
import { Places } from "./places.svelte.js";
import { RebasePreview } from "./rebase-preview.svelte.js";
import { RefreshSignals } from "./refresh-signals.svelte.js";
import { RepoKeys } from "./repo-keys.js";
import { RepoReview } from "./repo-review.svelte.js";
import { provideReviewCommitLinks } from "./review-commit-links.svelte.js";
import { ReviewDraftRecovery } from "./review-draft-recovery.svelte.js";
import { ReviewJumps } from "./review-jump.svelte.js";
import { sameData } from "./same-data.js";
import { SavedCommitDraft } from "./saved-commit-draft.svelte.js";
import { getScheduler } from "./scheduler.js";
import { treeViewPreference } from "./shared-settings.js";
import type { ShownFile } from "./shown-file.js";
import { StagingSelection } from "./staging-selection.svelte.js";
import { diffTakesComments } from "./takes-comments.js";
import { showToast } from "./toast.svelte.js";
import type { ContentMode, ReviewFilter, ThreadFilter } from "./types.js";
import { WayBack } from "./way-back.js";
import type { UncommittedCounts } from "./wip-row.js";
import {
	altersOpenFiles,
	type CurrentFile,
	readCurrentFile,
	readStagingFileDiff,
	type StagingFile,
} from "./working-tree-file.js";

/** What a repository's tab takes from the window. */
export interface RepoWorkspaceView {
	readonly repoPath: string;
	readonly mergePicks: MergePicksStore;
	/** Whether this is the tab on screen. Visited tabs stay mounted, so the
	 *  window's events need it to tell them apart. */
	readonly tabActive: boolean;
	/** Whether the window is in review mode. A tab joins when it becomes active. */
	readonly reviewActive: boolean;
	/** Hides review threads from the graph and the diff. */
	readonly reviewThreadsHidden: boolean;
	/** The review panel always shows what it picks, and the graph and the diff do
	 *  unless threads are hidden. */
	readonly threadFilter: ThreadFilter;
	readonly contentMode: ContentMode;
	readonly diffPreferences: DiffPreferences;
	readonly rightPaneCollapsed: boolean;
	readonly onrightpanecollapsedchange: (collapsed: boolean) => void;
	/** Puts the window in review mode, for the way back to the review. */
	readonly onenterreview: () => void;
	/** Review mode hides the graph, so showing a commit there means leaving it. */
	readonly onleavereview: () => void;
	readonly ondirtychange?: (counts: UncommittedCounts) => void;
	/** Told once what an update interrupted is back, or why it is not. */
	readonly onrecoveryready?: (error: string | null) => void;
}

interface GraphView {
	openFind(): void;
	scrollToOid(oid: string, isStillRequested?: () => boolean): Promise<void>;
	place(): GraphPlace | null;
	showPlace(place: GraphPlace): void;
	showGraph(graph: GraphResponse): void;
	loadedRows(): number;
	forgetRevision(): void;
}

interface DiffView {
	openFind(): void;
	readingPlace(): ReadingAnchor;
	jumpToThread(thread: Thread, line: number, side: Side): void;
}

type CommitDetailPanel = Component<ComponentProps<typeof CommitDetail>>;

/**
 * Everything open in one repository's tab, and how opening one thing moves the
 * others. Construct during component initialisation.
 */
export class RepoWorkspace {
	// The views on screen, each null while it is not drawn or its code still
	// loads.
	graph = $state<GraphView | null>(null);
	diffView = $state<DiffView | null>(null);
	versionView = $state<ReturnType<typeof FileVersionView> | null>(null);
	stagingPanel = $state<ReturnType<typeof StagingPanel> | null>(null);
	rebaseView = $state<ReturnType<typeof InteractiveRebase> | null>(null);

	/** The pane that lists the reviews. */
	reviewList = $state<HTMLElement | null>(null);

	/** The branch HEAD is on, undefined while it is detached or unread. */
	headBranch = $state<string>();
	/** Whether the refs the user hid are known. The graph's first page waits for
	 *  that, so it never paints a hidden ref first. */
	hiddenRefsKnown = $state(false);
	readonly #scheduler = getScheduler();
	readonly #treeView = fromStore(treeViewPreference);
	#renderedReads = $state(0);
	#gone = false;

	/** What the graph and the diff show of the review. */
	readonly reviewFilter = $derived.by<ReviewFilter>(() =>
		this.view.reviewThreadsHidden ? "none" : this.view.threadFilter,
	);

	/** The comments on the diff the center shows. */
	readonly diffComments = $derived.by(() =>
		this.diffs.commentsIn(
			this.review.diffThreads,
			this.review.comments.snapshots,
		),
	);
	/** The comments on the diff open over the rebase plan. */
	readonly rebaseComments = $derived.by(() =>
		this.rebase.commentsIn(
			this.review.comments.threads,
			this.review.comments.snapshots,
		),
	);
	/** The comments on what the user is looking at. */
	readonly commentsInFront: Thread[] = $derived.by(() =>
		this.#commentsInFront(),
	);

	readonly review: RepoReview;
	readonly signals: RefreshSignals;
	readonly dirtyCounts: DirtyCounts;
	readonly form = new CommitFormSession();
	readonly savedDraft: SavedCommitDraft;
	readonly finder: FileFinderRequest;
	readonly history: FileHistoryVisit;
	/** The version of a file the reader stepped to in its history. */
	readonly version: VersionRead;
	readonly places: Places;
	readonly wayBack: WayBack;
	/** The commit chosen in the graph. */
	readonly commit: CommitSelection<CommitDetailPanel>;
	readonly comparison: Comparison;
	readonly navigation: CommitNavigation;
	readonly staging: StagingSelection;
	readonly files: FileOpening;
	readonly rebase: RebasePreview;
	readonly diffs: OpenDiffs;
	readonly center: CenterView;
	readonly reviewJumps: ReviewJumps;
	readonly keys: RepoKeys;
	readonly #find: FindRequest<FindRoute>;
	/** The file open from the staging panel. The merge editor reads a conflicted
	 *  one. */
	readonly #stagingDiff: LiveFileDiff<StagingFile>;
	/** The file the finder opened. One that has gone, or stopped being readable,
	 *  drops its lines, so the user cannot select lines no longer in it. */
	readonly #currentFile: LiveFileDiff<CurrentFile>;
	/** The rendered Markdown reads its file for itself, so a change of the
	 *  repository has to tell it to. */
	readonly #rendered: CoalescedTask;

	constructor(
		private readonly view: RepoWorkspaceView,
		private readonly panels: Pick<typeof repoPanels, "CommitDetail">,
	) {
		const repo = view.repoPath;
		this.#rendered = new CoalescedTask(this.#scheduler, async () => {
			this.#renderedReads += 1;
		});
		this.review = new RepoReview(repo, this.#scheduler, {
			tabActive: () => view.tabActive,
			windowReviews: () => view.reviewActive,
			filter: () => this.reviewFilter,
			review: (open) => {
				if (open) view.onenterreview();
				else view.onleavereview();
			},
			ontoggle: (open) => {
				if (open) this.wayBack.leave({ intoReview: true });
				else this.wayBack.reviewClosed();
			},
		});
		this.signals = this.#followRepository();
		this.dirtyCounts = new DirtyCounts({
			scheduler: this.#scheduler,
			repository: this.#repository,
			onchange: (counts) => view.ondirtychange?.(counts),
		});
		this.#linkCommits();
		this.savedDraft = new SavedCommitDraft({
			repository: () => repo,
			form: this.form,
		});
		this.#stagingDiff = this.#stagingFileDiff();
		this.finder = this.#fileFinder();
		this.#currentFile = this.#currentFileDiff();
		this.history = new FileHistoryVisit({
			histories: new GitFileHistories(repo),
			diff: () => this.diffs.name,
		});
		this.version = new VersionRead({ versions: new GitFileVersions(repo) });
		$effect(() => {
			// A version shows its commit in the detail pane, as a chosen commit does.
			if (this.history.version !== null)
				untrack(() => {
					if (!this.review.open) this.#openDetailPane();
				});
		});
		this.commit = this.#commitSelection();
		this.comparison = new Comparison(this.#repository, this.diffOptions);
		this.navigation = this.#commitNavigation();
		this.staging = this.#stagingSelection();
		this.files = new FileOpening({
			navigation: this.navigation,
			commit: this.commit,
			comparison: this.comparison,
			staging: this.staging,
			stagingDiff: this.#stagingDiff,
			current: this.#currentFile,
			session: this.review.session,
			onopencurrent: () => this.finder.close(),
		});
		this.rebase = this.#rebasePreview();
		this.diffs = new OpenDiffs({
			comparison: this.comparison,
			commit: this.commit,
			staging: this.#stagingDiff,
			current: this.#currentFile,
			contentMode: () => view.contentMode,
			options: this.diffOptions,
		});
		this.center = new CenterView({
			tabActive: () => view.tabActive,
			review: this.review,
			rebase: this.rebase,
			diffs: this.diffs,
			versionOpen: () => this.history.version !== null,
		});
		this.places = this.#readerPlaces();
		this.wayBack = new WayBack({
			here: this.places.here,
			goTo: this.places.goTo,
			uncover: this.places.uncover,
			watch: () => this.navigation.intent(),
		});
		this.reviewJumps = this.#jumpsFromReview();
		this.keys = new RepoKeys({
			tabActive: () => view.tabActive,
			center: this.center,
			commit: this.commit,
			comparison: this.comparison,
			diffs: this.diffs,
			history: this.history,
			wayBack: this.wayBack,
			navigation: this.navigation,
			rebase: this.rebase,
			closeDiff: this.closeDiff,
		});
		this.#find = this.#findRequest();
		this.#keepDrafts();
		this.#followDiffOptions();
		onDestroy(() => this.#dispose());
	}

	/** The working tree's open file, or null when the center shows none. */
	get stagingFile(): StagingFile | null {
		return this.#stagingDiff.selected;
	}

	/** Grows each time the rendered Markdown has to be read again. */
	get renderedReads(): number {
		return this.#renderedReads;
	}

	/** Whether the file lists draw folders. */
	get treeView(): boolean {
		return this.#treeView.current.value;
	}

	readonly toggleTreeView = (): void => {
		const tree = !this.treeView;
		void treeViewPreference
			.update(() => tree)
			.catch(() => {
				showToast("Could not save the file view setting", "error");
			});
	};

	/** What every read of a diff asks for. */
	readonly diffOptions = (): DiffRequestOptions =>
		this.view.diffPreferences.requestOptions(this.view.contentMode);

	/** Whether the diff on show takes a new comment. */
	takesComments(diff: { compare: boolean; reviewMode: boolean }): boolean {
		return diffTakesComments({
			...diff,
			threadsHidden: this.view.reviewThreadsHidden,
		});
	}

	openFind(): void {
		this.#find.open();
	}

	openFoundFile(path: string, purpose: FinderPurpose): void {
		if (this.diffs.open && !this.center.showsReview) this.wayBack.leave();
		if (purpose === "history")
			this.openFileHistory({ side: { type: "workingTree" }, path });
		void this.files.current(path);
	}

	readonly openHistory = (target: PressTarget): void => {
		void this.history.press(target);
	};

	readonly openFileHistory = (shown: ShownFile): void => {
		this.openHistory({ kind: "file", shown });
	};

	/** The diff toolbar's history of its file, which a second press closes. */
	readonly toggleFileHistory = (shown: ShownFile): void => {
		if (this.showsHistoryOf(shown)) this.history.close();
		else this.openFileHistory(shown);
	};

	readonly showsHistoryOf = (shown: ShownFile): boolean =>
		this.history.presses({ kind: "file", shown });

	/** Shows a commit in the graph, from a view that would go on covering it. */
	readonly showInGraph = (oid: string): void => {
		this.wayBack.leave();
		this.navigation.cancelPress();
		this.files.closeAll();
		this.history.close();
		if (this.review.open) void this.reviewJumps.toCommit(oid);
		else void this.navigation.goTo(oid);
	};

	/** Follows a link to a commit from a comment, the review panel or a version's
	 *  commit. From a diff outside the review, the diff follows to that commit. */
	readonly followCommit = (oid: string): void => {
		if (this.review.open || this.history.version !== null)
			this.showInGraph(oid);
		else void this.navigation.jumpTo(oid);
	};

	/** Closes the diff on show, and the history read from it. */
	readonly closeDiff = (): void => {
		this.navigation.cancelPress();
		this.diffs.close();
		this.history.close();
	};

	/** Shows the uncommitted changes. */
	readonly showUncommitted = (): void => {
		if (this.comparison.requested !== null) this.comparison.close();
		this.navigation.clear();
		this.#openDetailPane();
	};

	readonly focusDraftSummary = async (): Promise<void> => {
		this.showUncommitted();
		await tick();
		await this.stagingPanel?.focusDraftSummary();
	};

	/** The repository on show, or null once its view is gone. */
	readonly #repository = (): string | null =>
		this.#gone ? null : this.view.repoPath;

	#commentsInFront(): Thread[] {
		if (this.comparison.requested) return [];
		if (this.center.showsRebase) {
			const { diff, shownDetail } = this.rebase;
			if (diff.path) return this.rebaseComments;
			return shownDetail ? this.review.notesOn(shownDetail.oid) : [];
		}
		if (this.diffs.path !== null) return this.diffComments;

		const { oid, details } = this.commit;
		return oid && details.detail ? this.review.notesOn(details.detail.oid) : [];
	}

	#openDetailPane(): void {
		if (this.view.rightPaneCollapsed)
			this.view.onrightpanecollapsedchange(false);
	}

	#followRepository(): RefreshSignals {
		return new RefreshSignals({
			scheduler: this.#scheduler,
			repository: () => this.view.repoPath,
			active: () => this.view.tabActive,
			onrefresh: () => this.history.localWorkChanged(),
			onserverreplaced: () => this.graph?.forgetRevision(),
			readsAfter: (paths) => [
				this.dirtyCounts.refresh,
				...(altersOpenFiles(paths, this.#openPaths()) ? this.#openReads() : []),
			],
		});
	}

	/** The working-tree files whose content is on show. */
	#openPaths(): string[] {
		const staged = this.stagingFile;
		return [
			staged?.kind === "conflicted" ? undefined : staged?.path,
			this.#currentFile.selected?.path,
		].filter((path) => path !== undefined);
	}

	#openReads(): CoalescedTask[] {
		return [
			this.#rendered,
			this.#stagingDiff.readAfterChange(),
			this.#currentFile.readAfterChange(),
		].filter((read) => read !== null);
	}

	/** Makes the hashes in a comment links to their commits. */
	#linkCommits(): void {
		const lookups = $derived.by(() => {
			// A fetch or a change of history can bring a commit that was missing.
			void this.signals.repository;
			void this.signals.graphRevision;
			const path = this.view.repoPath;
			return new CommitHashLookups((hashes) =>
				safeInvoke("resolve_commit_hashes", { path, hashes }),
			);
		});
		provideReviewCommitLinks({
			resolve: (hashes) => lookups.resolve(hashes),
			navigate: (oid) => {
				if (!this.view.tabActive) return;
				if (this.center.showsRebase) void this.rebase.focus(oid);
				else this.followCommit(oid);
			},
		});
	}

	#stagingFileDiff(): LiveFileDiff<StagingFile> {
		return new LiveFileDiff<StagingFile>({
			scheduler: this.#scheduler,
			repository: this.#repository,
			options: this.diffOptions,
			read: readStagingFileDiff,
			reads: (file) => file.kind !== "conflicted",
			couldNotOpen: () => "Failed to load diff",
			keepsLinesOnFailure: true,
		});
	}

	#currentFileDiff(): LiveFileDiff<CurrentFile> {
		return new LiveFileDiff<CurrentFile>({
			scheduler: this.#scheduler,
			repository: this.#repository,
			options: this.diffOptions,
			read: readCurrentFile,
			reads: () => true,
			couldNotOpen: ({ path }) => `Could not open ${path}`,
			keepsLinesOnFailure: false,
		});
	}

	#fileFinder(): FileFinderRequest {
		const { comments } = this.review;
		return new FileFinderRequest({
			repository: this.#repository,
			available: (purpose) =>
				purpose === "history"
					? this.view.tabActive && !this.center.showsRebase
					: this.view.reviewActive && this.center.reviewVisible,
			review: () =>
				comments.revision === 0
					? null
					: {
							activeReviewId: comments.activeReviewId,
							shownReviewId: comments.shownReviewId,
						},
		});
	}

	#commitSelection(): CommitSelection<CommitDetailPanel> {
		return new CommitSelection({
			scheduler: this.#scheduler,
			repository: this.#repository,
			options: this.diffOptions,
			treeView: () => this.treeView,
			loadDetailPanel: () => this.panels.CommitDetail(),
			onland: () => this.#stagingDiff.close(),
			onopenfile: (path) => {
				this.#currentFile.close();
				// The review makes way for the file pressed.
				if (this.review.open && this.commit.diff.path !== path)
					this.review.session.showDiff();
			},
		});
	}

	#commitNavigation(): CommitNavigation {
		return new CommitNavigation({
			commit: this.commit,
			comparison: this.comparison,
			repository: this.#repository,
			options: this.diffOptions,
			graph: () => this.graph,
			onselect: () => {
				// Review mode has no detail pane to open, and its panel makes way for
				// the commit pressed.
				if (this.review.open) this.review.session.showDiff();
				else this.#openDetailPane();
			},
			oncompare: () => this.#openDetailPane(),
			onjump: () => this.wayBack.leave(),
		});
	}

	#stagingSelection(): StagingSelection {
		return new StagingSelection({
			diff: this.#stagingDiff,
			mergePicks: this.view.mergePicks,
			repository: this.#repository,
			treeView: () => this.treeView,
			list: () => this.stagingPanel,
			recount: () => this.dirtyCounts.refresh.run(),
			onopen: () => {
				this.navigation.cancelPress();
				// The review panel covers even the file already open.
				if (this.review.open) this.review.session.showDiff();
			},
			onaction: () => this.history.localWorkChanged(),
			onreload: () => {
				this.#renderedReads += 1;
			},
			inFront: () => {
				const unmoved = this.navigation.intent();

				return () =>
					unmoved() &&
					this.view.tabActive &&
					!this.center.showsRebase &&
					!this.center.showsReview;
			},
		});
	}

	#rebasePreview(): RebasePreview {
		return new RebasePreview({
			repository: this.#repository,
			options: this.diffOptions,
			onopen: () => this.history.close(),
			onrewritten: () => {
				this.#stagingDiff.close();
				this.navigation.clear();
			},
		});
	}

	#jumpsFromReview(): ReviewJumps {
		const { review } = this;
		return new ReviewJumps({
			navigation: this.navigation,
			commit: this.commit,
			session: review.session,
			openCurrentFile: this.files.current,
			openPath: () => (this.diffs.open ? this.diffs.path : null),
			diff: () => this.diffView,
			reviewShown: (thread) =>
				this.view.reviewActive &&
				review.open &&
				review.comments.shownReviewId === thread.review_id,
			leaveReview: () => review.show(false),
		});
	}

	#readerPlaces(): Places {
		return new Places({
			navigation: this.navigation,
			commit: this.commit,
			comparison: this.comparison,
			diffs: this.diffs,
			history: this.history,
			files: this.files,
			review: this.review,
			showsReview: () => this.center.showsReview,
			graph: () => this.graph,
			diff: () => this.diffView,
			version: () => this.versionView,
			closeDiff: this.closeDiff,
		});
	}

	#findRequest(): FindRequest<FindRoute> {
		return new FindRequest<FindRoute>({
			shown: () => this.center.findRoute,
			active: () => this.view.tabActive,
			searchable: (route) => {
				if (route === "graph") return this.graph;
				if (route === "version") return this.versionView;
				if (route === "diff") return this.diffView;

				return this.rebaseView?.findTarget() ?? null;
			},
		});
	}

	/** Puts back what an update interrupted, and keeps what the next one would. */
	#keepDrafts(): void {
		const { review, savedDraft } = this;
		const { comments, editors } = review;
		const savedComment = new ReviewDraftRecovery({
			repository: this.#repository,
			comments,
			editors,
			open: this.files.commented,
			shows: (target, reviewId) =>
				review.composerFor(this.diffs.composerTarget) ===
					editors.composer(target, reviewId) &&
				this.diffs.open &&
				!this.diffs.error,
		});
		void Promise.all([savedDraft.restored, savedComment.finished]).then(() => {
			if (!this.#gone)
				this.view.onrecoveryready?.(savedDraft.error ?? savedComment.error);
		});
		keepDraftsThroughUpdate({
			repository: () => this.view.repoPath,
			form: this.form,
			editors,
			mergePicks: () => this.view.mergePicks,
			savedCommit: savedDraft,
			savedComment,
		});
	}

	/** Every tab shares the content mode and the diff settings, so a change made
	 *  in one reads the diffs open in each again, the hidden ones too. */
	#followDiffOptions(): void {
		let read = untrack(this.diffOptions);
		$effect(() => {
			const options = this.diffOptions();
			if (sameData(options, read)) return;

			read = options;
			this.diffs.reloadAll(options);
			const { diff } = this.rebase;
			if (diff.path) void diff.reload(diff.path, options);
		});
	}

	#dispose(): void {
		this.#gone = true;
		this.signals.dispose();
		this.#rendered.dispose();
		this.dirtyCounts.refresh.dispose();
		this.#stagingDiff.dispose();
		this.#currentFile.dispose();
	}
}
