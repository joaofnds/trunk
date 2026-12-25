import { onDestroy, tick, untrack } from "svelte";
import { fromStore } from "svelte/store";
import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileStatus, Side, Thread } from "../command-replies.js";
import type { DiffPreferences } from "../diff/diff-preferences.svelte.js";
import type { ReadingAnchor } from "../diff/diff-reading-place.svelte.js";
import type { ContentMode } from "../files/diff-modes.js";
import { pathKey } from "../files/file-status.js";
import type { ShownFile } from "../files/shown-file.js";
import { GraphPages } from "../graph/graph-pages.svelte.js";
import type { GraphPlace } from "../graph/graph-scroller.svelte.js";
import { wipStatsOf } from "../graph/wip-badges.js";
import { GitFileHistories } from "../history/file-history.js";
import { FileHistoryVisit } from "../history/file-history-visit.svelte.js";
import {
	GitFileVersions,
	VersionRead,
} from "../history/file-version.svelte.js";
import type { PressTarget } from "../history/history-press.svelte.js";
import { RebasePreview } from "../rebase/rebase-preview.svelte.js";
import { HiddenRefs } from "../refs/hidden-refs.svelte.js";
import { RepoRefs } from "../refs/repo-refs.svelte.js";
import { RepoReview } from "../review/repo-review.svelte.js";
import type { ReviewFilter } from "../review/review-filter.js";
import { diffTakesComments } from "../review/takes-comments.js";
import type { WindowReview } from "../review/window-review.svelte.js";
import { sameData } from "../same-data.js";
import { getScheduler } from "../scheduler.js";
import { treeViewPreference } from "../settings/shared-settings.js";
import { StagingSelection } from "../staging/staging-selection.svelte.js";
import { WorkingTree } from "../staging/working-tree.svelte.js";
import type {
	StagingFile,
	StagingSection,
} from "../staging/working-tree-file.js";
import type { TabState } from "../tabs/tab-states.svelte.js";
import { showToast } from "../toast.svelte.js";
import { AnnouncedChanges } from "./announced-changes.svelte.js";
import { CenterView, type FindRoute } from "./center-view.svelte.js";
import { CommitNavigation } from "./commit-navigation.svelte.js";
import { CommitSelection } from "./commit-selection.svelte.js";
import { Comparison } from "./comparison.svelte.js";
import type { FinderPurpose } from "./file-finder.js";
import { FileFinderRequest } from "./file-finder-request.svelte.js";
import { FileOpening } from "./file-opening.js";
import { FindRequest, type Searchable } from "./find-request.svelte.js";
import { OpenDiffs } from "./open-diffs.svelte.js";
import { OpenWorkingFiles } from "./open-working-files.svelte.js";
import { Places } from "./places.svelte.js";
import { linkRepoCommits } from "./repo-commit-links.svelte.js";
import { RepoDrafts } from "./repo-drafts.svelte.js";
import { RepoKeys } from "./repo-keys.js";
import { ReviewJumps } from "./review-jump.svelte.js";
import type { WindowPanes } from "./side-panes.svelte.js";
import { WayBack } from "./way-back.js";

export interface RepoWorkspaceView {
	readonly repoPath: string;
	readonly tab: TabState;
	/** Visited tabs stay mounted, so the window's events need this to tell
	 *  them apart. */
	readonly tabActive: boolean;
	readonly windowReview: WindowReview;
	readonly contentMode: ContentMode;
	readonly diffPreferences: DiffPreferences;
	readonly panes: WindowPanes;
}

interface GraphView extends Searchable {
	scrollToOid(oid: string, isStillRequested: () => boolean): Promise<void>;
	place(): GraphPlace | null;
	showPlace(place: GraphPlace): void;
}

interface DiffView extends Searchable {
	readingPlace(): ReadingAnchor | null;
	jumpToThread(thread: Thread, line: number, side: Side): void;
}

interface VersionView extends Searchable {
	readingPlace(): ReadingAnchor | null;
}

interface StagingView {
	filteredFiles(section: StagingSection): readonly FileStatus[];
	focusDraftSummary(): Promise<void>;
}

interface RebaseView {
	findTarget(): Searchable | null;
}

export class RepoWorkspace<DetailPanel> {
	graph = $state<GraphView | null>(null);
	diffView = $state<DiffView | null>(null);
	versionView = $state<VersionView | null>(null);
	stagingPanel = $state<StagingView | null>(null);
	rebaseView = $state<RebaseView | null>(null);

	reviewList = $state<HTMLElement | null>(null);

	readonly #scheduler = getScheduler();
	readonly #treeView = fromStore(treeViewPreference);
	#gone = false;

	readonly reviewFilter = $derived.by<ReviewFilter>(() => {
		const { threadsHidden, threadFilter } = this.view.windowReview;

		return threadsHidden ? "none" : threadFilter;
	});

	readonly diffComments = $derived.by(() =>
		this.diffs.commentsIn(
			this.review.diffThreads,
			this.review.comments.snapshots,
		),
	);
	readonly rebaseComments = $derived.by(() =>
		this.rebase.commentsIn(
			this.review.comments.threads,
			this.review.comments.snapshots,
		),
	);
	readonly commentsInFront: readonly Thread[] = $derived.by(() =>
		this.#commentsInFront(),
	);

	readonly review: RepoReview;
	readonly changes: AnnouncedChanges;
	readonly workingTree: WorkingTree;
	readonly wipStats = $derived.by(() => wipStatsOf(this.workingTree.changed));
	readonly refs: RepoRefs;
	readonly hiddenRefs: HiddenRefs;
	readonly graphPages: GraphPages;
	readonly drafts: RepoDrafts;
	readonly finder: FileFinderRequest;
	readonly history: FileHistoryVisit;
	readonly version: VersionRead;
	readonly places: Places;
	readonly wayBack: WayBack;
	readonly commit: CommitSelection<DetailPanel>;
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
		loadDetailPanel: () => Promise<{ default: DetailPanel }>,
	) {
		this.review = this.#repoReview();
		this.changes = this.#announcedChanges();
		this.workingTree = this.#readWorkingTree();
		this.refs = new RepoRefs(view.repoPath, this.#scheduler, this.changes);
		this.hiddenRefs = this.#hideRefs();
		this.graphPages = this.#readGraph();
		this.#workingFiles = this.#openWorkingFiles();
		this.finder = this.#fileFinder();
		this.history = this.#fileHistory();
		this.version = new VersionRead({
			versions: new GitFileVersions(view.repoPath),
		});
		this.commit = this.#commitSelection(loadDetailPanel);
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
			changes: this.changes,
			navigate: this.#followLink,
		});
		this.#showVersionCommits();
		this.#followDiffOptions();
		onDestroy(() => this.#dispose());
	}

	get stagingFile(): StagingFile | null {
		return this.#workingFiles.staging.selected;
	}

	get renderedReads(): number {
		return this.#workingFiles.renderedReads;
	}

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

	readonly diffOptions = (): DiffRequestOptions =>
		this.view.diffPreferences.requestOptions(this.view.contentMode);

	takesComments(diff: { compare: boolean; reviewMode: boolean }): boolean {
		return diffTakesComments({
			...diff,
			threadsHidden: this.view.windowReview.threadsHidden,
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

	readonly toggleFileHistory = (shown: ShownFile): void => {
		if (this.showsHistoryOf(shown)) this.history.close();
		else this.openFileHistory(shown);
	};

	readonly showsHistoryOf = (shown: ShownFile): boolean =>
		this.history.presses({ kind: "file", shown });

	readonly showInGraph = (oid: string): void => {
		this.wayBack.leave();
		this.navigation.cancelPress();
		this.files.closeAll();
		this.history.close();
		if (this.review.open) void this.reviewJumps.toCommit(oid);
		else void this.navigation.goTo(oid);
	};

	readonly followCommit = (oid: string): void => {
		if (this.review.open || this.history.version !== null) {
			this.showInGraph(oid);
		} else {
			void this.navigation.jumpTo(oid);
		}
	};

	readonly closeDiff = (): void => {
		this.navigation.cancelPress();
		this.diffs.close();
		this.history.close();
	};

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

	readonly #repository = (): string | null =>
		this.#gone ? null : this.view.repoPath;

	readonly #followLink = (oid: string): void => {
		if (!this.view.tabActive) return;
		if (this.center.showsRebase) void this.rebase.focus(oid);
		else this.followCommit(oid);
	};

	#commentsInFront(): readonly Thread[] {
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
		const detailPane = this.view.panes.detailPane;
		if (detailPane.collapsed) detailPane.collapse(false);
	}

	#repoReview(): RepoReview {
		const view = this.view;
		return new RepoReview(view.repoPath, this.#scheduler, {
			tabActive: () => view.tabActive,
			windowReviews: () => view.windowReview.open,
			filter: () => this.reviewFilter,
			review: (open) => {
				view.windowReview.open = open;
			},
			ontoggle: (open) => {
				if (open) this.wayBack.leave({ intoReview: true });
				else this.wayBack.reviewClosed();
			},
		});
	}

	#readWorkingTree(): WorkingTree {
		return new WorkingTree(this.view.repoPath, {
			scheduler: this.#scheduler,
			changes: this.changes,
			onstatus: () => {
				this.view.tab.dirty = this.workingTree.dirty;
				this.staging.keepListed();
			},
		});
	}

	#hideRefs(): HiddenRefs {
		const changes = this.changes;
		return new HiddenRefs(this.view.repoPath, {
			get listening() {
				return changes.listening;
			},
			loadedRows: () => this.graphPages.commits.length,
			onlaidout: (graph) => this.graphPages.show(graph),
		});
	}

	#readGraph(): GraphPages {
		return new GraphPages({
			repository: () => this.view.repoPath,
			changes: this.changes,
			hiddenRefsKnown: () => this.hiddenRefs.known,
			inFront: () => this.view.tabActive && !this.center.coversGraph,
			dirty: () => this.workingTree.dirty,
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
			mergePicks: () => this.view.tab.mergePicks,
			open: this.files.commented,
			composerTarget: () =>
				this.diffs.open && !this.diffs.error ? this.diffs.composerTarget : null,
			onrecovered: (error) => this.view.tab.recovered(error),
		});
	}

	#showVersionCommits(): void {
		$effect(() => {
			if (this.history.version === null) return;

			untrack(() => {
				if (!this.review.open) this.#openDetailPane();
			});
		});
	}

	#announcedChanges(): AnnouncedChanges {
		return new AnnouncedChanges({
			scheduler: this.#scheduler,
			repository: () => this.view.repoPath,
			active: () => this.view.tabActive,
			onrefresh: () => this.history.localWorkChanged(),
			onserverreplaced: () => this.graphPages.forgetRevision(),
			readsAfter: (paths) => this.#workingFiles.readsAfter(paths),
		});
	}

	#fileFinder(): FileFinderRequest {
		const comments = this.review.comments;
		return new FileFinderRequest({
			repository: this.#repository,
			available: (purpose) =>
				purpose === "history"
					? this.view.tabActive && !this.center.showsRebase
					: this.view.windowReview.open && this.center.reviewVisible,
			review: () =>
				comments.revision === 0
					? null
					: {
							activeReviewId: comments.activeReviewId,
							shownReviewId: comments.shownReviewId,
						},
		});
	}

	#commitSelection(
		loadDetailPanel: () => Promise<{ default: DetailPanel }>,
	): CommitSelection<DetailPanel> {
		return new CommitSelection({
			scheduler: this.#scheduler,
			repository: this.#repository,
			options: this.diffOptions,
			treeView: () => this.treeView,
			loadDetailPanel,
			onland: () => this.#workingFiles.staging.close(),
			onopenfile: (path) => {
				this.#workingFiles.current.close();
				if (this.commit.diff.path !== path) this.review.session.showDiff();
			},
		});
	}

	#commitNavigation(): CommitNavigation {
		return new CommitNavigation({
			commit: this.commit,
			comparison: this.comparison,
			pages: this.graphPages,
			repository: this.#repository,
			options: this.diffOptions,
			graph: () => this.graph,
			onselect: () => {
				if (this.review.open) this.review.session.showDiff();
				else this.#openDetailPane();
			},
			oncompare: () => this.#openDetailPane(),
			onjump: () => this.wayBack.leave(),
		});
	}

	#stagingSelection(): StagingSelection {
		return new StagingSelection({
			tree: this.workingTree,
			diff: this.#workingFiles.staging,
			mergePicks: this.view.tab.mergePicks,
			repository: this.#repository,
			treeView: () => this.treeView,
			filtered: (section) => this.stagingPanel?.filteredFiles(section) ?? null,
			onopen: () => {
				this.navigation.cancelPress();
				this.review.session.showDiff();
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
		const review = this.review;
		return new ReviewJumps(this.#scheduler, {
			navigation: this.navigation,
			commit: this.commit,
			session: review.session,
			openCurrentFile: this.files.current,
			openPath: () => (this.diffs.open ? this.diffs.path : null),
			diff: () => this.diffView,
			reviewShown: (thread) =>
				this.view.windowReview.open &&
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

	/** Every tab shares the diff settings, so a change made in one reads the
	 *  diffs open in each again. */
	#followDiffOptions(): void {
		let read = untrack(this.diffOptions);
		$effect(() => {
			const options = this.diffOptions();
			if (sameData(options, read)) return;

			read = options;
			this.diffs.reloadAll(options);
			void this.rebase.diff.reread(options);
		});
	}

	#dispose(): void {
		this.#gone = true;
		this.changes.dispose();
		this.#workingFiles.dispose();
	}
}
