import {
	type Component,
	type ComponentProps,
	onDestroy,
	tick,
	untrack,
} from "svelte";
import { fromStore } from "svelte/store";
import type CommitDetail from "../../components/commit/CommitDetail.svelte";
import type FileVersionView from "../../components/history/FileVersionView.svelte";
import type InteractiveRebase from "../../components/rebase/InteractiveRebase.svelte";
import type { repoPanels } from "../../components/repo/repo-panels.js";
import type StagingPanel from "../../components/staging/StagingPanel.svelte";
import type { DiffRequestOptions } from "../command-arguments.js";
import type { GraphResponse, Side, Thread } from "../command-replies.js";
import type { DiffPreferences } from "../diff/diff-preferences.svelte.js";
import type { ReadingAnchor } from "../diff/diff-reading-place.svelte.js";
import { pathKey } from "../files/file-status.js";
import type { ShownFile } from "../files/shown-file.js";
import type { GraphPlace } from "../graph/graph-scroller.svelte.js";
import type { UncommittedCounts } from "../graph/wip-row.js";
import { GitFileHistories } from "../history/file-history.js";
import { FileHistoryVisit } from "../history/file-history-visit.svelte.js";
import {
	GitFileVersions,
	VersionRead,
} from "../history/file-version.svelte.js";
import type { PressTarget } from "../history/history-press.svelte.js";
import type { MergePicksStore } from "../merge/merge-picks.js";
import { RebasePreview } from "../rebase/rebase-preview.svelte.js";
import { RepoReview } from "../review/repo-review.svelte.js";
import { ReviewJumps } from "../review/review-jump.svelte.js";
import { diffTakesComments } from "../review/takes-comments.js";
import { sameData } from "../same-data.js";
import { getScheduler } from "../scheduler.js";
import { treeViewPreference } from "../settings/shared-settings.js";
import { StagingSelection } from "../staging/staging-selection.svelte.js";
import { showToast } from "../toast.svelte.js";
import type { ContentMode, ReviewFilter, ThreadFilter } from "../types.js";
import { CenterView, type FindRoute } from "./center-view.svelte.js";
import { CommitNavigation } from "./commit-navigation.svelte.js";
import { CommitSelection } from "./commit-selection.svelte.js";
import { Comparison } from "./comparison.svelte.js";
import { DirtyCounts } from "./dirty-counts.svelte.js";
import type { FinderPurpose } from "./file-finder.js";
import { FileFinderRequest } from "./file-finder-request.svelte.js";
import { FileOpening } from "./file-opening.js";
import { FindRequest } from "./find-request.svelte.js";
import { OpenDiffs } from "./open-diffs.svelte.js";
import { OpenWorkingFiles } from "./open-working-files.svelte.js";
import { Places } from "./places.svelte.js";
import { RefreshSignals } from "./refresh-signals.svelte.js";
import { linkRepoCommits } from "./repo-commit-links.svelte.js";
import { RepoDrafts } from "./repo-drafts.svelte.js";
import { RepoKeys } from "./repo-keys.js";
import { WayBack } from "./way-back.js";
import type { StagingFile } from "./working-tree-file.js";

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
	readonly drafts: RepoDrafts;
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
	readonly #workingFiles: OpenWorkingFiles;

	constructor(
		private readonly view: RepoWorkspaceView,
		private readonly panels: Pick<typeof repoPanels, "CommitDetail">,
	) {
		this.review = this.#repoReview();
		this.signals = this.#followRepository();
		this.dirtyCounts = this.#countDirty();
		this.#workingFiles = this.#openWorkingFiles();
		this.finder = this.#fileFinder();
		this.history = this.#fileHistory();
		this.version = new VersionRead({
			versions: new GitFileVersions(view.repoPath),
		});
		this.commit = this.#commitSelection();
		this.comparison = new Comparison(this.#repository, this.diffOptions);
		this.navigation = this.#commitNavigation();
		this.staging = this.#stagingSelection();
		this.files = this.#fileOpening();
		this.rebase = this.#rebasePreview();
		this.diffs = this.#openDiffs();
		this.center = this.#centerView();
		this.places = this.#readerPlaces();
		this.wayBack = this.#trackWayBack();
		this.reviewJumps = this.#jumpsFromReview();
		this.keys = this.#repoKeys();
		this.#find = this.#findRequest();
		this.drafts = this.#repoDrafts();

		linkRepoCommits({
			repoPath: view.repoPath,
			signals: this.signals,
			navigate: this.#followLink,
		});
		this.#showVersionCommits();
		this.#followDiffOptions();
		onDestroy(() => this.#dispose());
	}

	/** The working tree's open file, or null when the center shows none. */
	get stagingFile(): StagingFile | null {
		return this.#workingFiles.staging.selected;
	}

	/** Grows each time the rendered Markdown has to be read again. */
	get renderedReads(): number {
		return this.#workingFiles.renderedReads;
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

	openFoundFile(found: string, purpose: FinderPurpose): void {
		const path = pathKey(found);
		if (this.diffs.open && !this.center.showsReview) this.wayBack.leave();
		if (purpose === "history") {
			this.history.close();
			this.openFileHistory({ side: { type: "workingTree" }, path });
		}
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

	/** Goes to the commit a hash in a comment names. */
	readonly #followLink = (oid: string): void => {
		if (!this.view.tabActive) return;
		if (this.center.showsRebase) void this.rebase.focus(oid);
		else this.followCommit(oid);
	};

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

	#repoReview(): RepoReview {
		const { view } = this;
		return new RepoReview(view.repoPath, this.#scheduler, {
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
	}

	#countDirty(): DirtyCounts {
		return new DirtyCounts({
			scheduler: this.#scheduler,
			repository: this.#repository,
			onchange: (counts) => this.view.ondirtychange?.(counts),
		});
	}

	#openWorkingFiles(): OpenWorkingFiles {
		return new OpenWorkingFiles({
			scheduler: this.#scheduler,
			repository: this.#repository,
			options: this.diffOptions,
		});
	}

	#fileHistory(): FileHistoryVisit {
		return new FileHistoryVisit({
			histories: new GitFileHistories(this.view.repoPath),
			diff: () => this.diffs.name,
		});
	}

	#fileOpening(): FileOpening {
		return new FileOpening({
			navigation: this.navigation,
			commit: this.commit,
			comparison: this.comparison,
			staging: this.staging,
			workingFiles: this.#workingFiles,
			session: this.review.session,
			onopencurrent: () => this.finder.close(),
		});
	}

	#openDiffs(): OpenDiffs {
		return new OpenDiffs({
			comparison: this.comparison,
			commit: this.commit,
			workingFiles: this.#workingFiles,
			contentMode: () => this.view.contentMode,
			options: this.diffOptions,
		});
	}

	#centerView(): CenterView {
		return new CenterView({
			tabActive: () => this.view.tabActive,
			review: this.review,
			rebase: this.rebase,
			diffs: this.diffs,
			versionOpen: () => this.history.version !== null,
		});
	}

	#trackWayBack(): WayBack {
		return new WayBack({
			here: this.places.here,
			goTo: this.places.goTo,
			uncover: this.places.uncover,
			watch: () => this.navigation.intent(),
		});
	}

	#repoKeys(): RepoKeys {
		return new RepoKeys({
			tabActive: () => this.view.tabActive,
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
	}

	#repoDrafts(): RepoDrafts {
		return new RepoDrafts({
			repoPath: this.view.repoPath,
			repository: this.#repository,
			review: this.review,
			mergePicks: () => this.view.mergePicks,
			open: this.files.commented,
			composerTarget: () =>
				this.diffs.open && !this.diffs.error ? this.diffs.composerTarget : null,
			onrecovered: (error) => this.view.onrecoveryready?.(error),
		});
	}

	/** A version shows its commit in the detail pane, as a chosen commit does. */
	#showVersionCommits(): void {
		$effect(() => {
			if (this.history.version === null) return;

			untrack(() => {
				if (!this.review.open) this.#openDetailPane();
			});
		});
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
				...this.#workingFiles.readsAfter(paths),
			],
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
			onland: () => this.#workingFiles.staging.close(),
			onopenfile: (path) => {
				this.#workingFiles.current.close();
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
			diff: this.#workingFiles.staging,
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
			onreload: () => this.#workingFiles.readRenderedAgain(),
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
				this.#workingFiles.staging.close();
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
		this.dirtyCounts.refresh.dispose();
		this.#workingFiles.dispose();
	}
}
