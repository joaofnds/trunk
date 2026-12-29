import { onDestroy, tick, untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileStatus, Side, Thread } from "../command-replies.js";
import type { DiffPreferences } from "../diff/diff-preferences.svelte.js";
import type { DiffReview } from "../diff/diff-review.js";
import { GitFileVersions, VersionRead } from "../diff/file-version.svelte.js";
import type { ContentMode } from "../files/diff-modes.js";
import { pathKey } from "../files/file-status.js";
import type { ShownFile } from "../files/shown-file.js";
import { GraphPages } from "../graph/graph-pages.svelte.js";
import { wipStatsOf } from "../graph/wip-badges.js";
import { GitFileHistories } from "../history/file-history.js";
import { FileHistoryVisit } from "../history/file-history-visit.svelte.js";
import type { PressTarget } from "../history/history-press.svelte.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { RebasePreview } from "../rebase/rebase-preview.svelte.js";
import { HiddenRefs } from "../refs/hidden-refs.svelte.js";
import { RepoRefs } from "../refs/repo-refs.svelte.js";
import { RepoReview } from "../review/repo-review.svelte.js";
import type { ReviewFilter } from "../review/review-filter.js";
import type { WindowReview } from "../review/window-review.svelte.js";
import { sameData } from "../same-data.js";
import { getScheduler } from "../scheduler.js";
import type { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import { WorkingTree } from "../staging/working-tree.svelte.js";
import type { StagingSection } from "../staging/working-tree-file.js";
import type { TabState } from "../tabs/tab-states.svelte.js";
import { AnnouncedChanges } from "./announced-changes.svelte.js";
import { CenterView, type FindRoute } from "./center-view.svelte.js";
import type { FinderPurpose } from "./file-finder.js";
import { FileFinderRequest } from "./file-finder-request.svelte.js";
import { FindRequest, type Searchable } from "./find-request.svelte.js";
import { OpenFiles } from "./open-files.svelte.js";
import {
	type PlacedGraph,
	Places,
	type ReadableView,
} from "./places.svelte.js";
import { linkRepoCommits } from "./repo-commit-links.svelte.js";
import { RepoDrafts } from "./repo-drafts.svelte.js";
import { RepoKeys } from "./repo-keys.js";
import { ReviewJumps } from "./review-jump.svelte.js";
import { type CommentedDiff, ReviewedDiff } from "./reviewed-diff.svelte.js";
import type { WindowPanes } from "./side-panes.svelte.js";
import { WayBack } from "./way-back.js";

export interface RepoWorkspaceView {
	readonly repoPath: string;
	readonly tab: TabState;
	readonly tabActive: boolean;
	readonly windowFocused: boolean;
	readonly windowReview: WindowReview;
	readonly contentMode: ContentMode;
	readonly diffPreferences: DiffPreferences;
	readonly treeView: LoadedPreference<boolean>;
	readonly panes: WindowPanes;
}

interface GraphView extends Searchable, PlacedGraph {
	scrollToOid(oid: string, isStillRequested: () => boolean): Promise<void>;
}

interface DiffView extends Searchable, ReadableView {
	jumpToThread(thread: Thread, line: number, side: Side): void;
}

interface StagingView {
	filteredFiles(section: StagingSection): readonly FileStatus[];
	focusDraftSummary(): Promise<void>;
}

interface MessageEditorView {
	readonly open: OpenMessageEditor;
}

interface RebaseView {
	findTarget(): Searchable | null;
}

export class RepoWorkspace {
	graph = $state<GraphView | null>(null);
	diffView = $state<DiffView | null>(null);
	versionView = $state<(Searchable & ReadableView) | null>(null);
	stagingPanel = $state<StagingView | null>(null);
	rebaseView = $state<RebaseView | null>(null);
	messageEditor = $state<MessageEditorView | null>(null);

	reviewList = $state<HTMLElement | null>(null);

	readonly #scheduler = getScheduler();
	#gone = false;

	readonly reviewFilter = $derived.by<ReviewFilter>(() => {
		const { threadsHidden, threadFilter } = this.view.windowReview;

		return threadsHidden ? "none" : threadFilter;
	});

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
	readonly files: OpenFiles;
	readonly diffReview: DiffReview;
	readonly rebase: RebasePreview;
	readonly rebaseReview: DiffReview;
	readonly center: CenterView;
	readonly reviewJumps: ReviewJumps;
	readonly keys: RepoKeys;
	readonly #find: FindRequest<FindRoute>;

	constructor(
		private readonly view: RepoWorkspaceView,
		loadDetailPanel: () => Promise<unknown>,
	) {
		this.review = this.#repoReview();
		this.changes = this.#announcedChanges();
		this.workingTree = this.#readWorkingTree();
		this.refs = new RepoRefs(view.repoPath, this.#scheduler, this.changes);
		this.hiddenRefs = this.#hideRefs();
		this.graphPages = this.#readGraph();
		this.finder = this.#fileFinder();
		this.history = this.#fileHistory();
		this.version = new VersionRead({
			versions: new GitFileVersions(view.repoPath),
		});
		this.files = this.#openFiles(loadDetailPanel);
		this.diffReview = this.#reviewOf(this.files.diffs, {
			inReviewMode: () => this.review.open,
		});
		this.rebase = this.#rebasePreview();
		this.rebaseReview = this.#reviewOf(this.rebase, {
			inReviewMode: () => false,
		});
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
		this.#followIgnoredWhitespace();
		onDestroy(() => this.#dispose());
	}

	get treeView(): boolean {
		return this.view.treeView.value;
	}

	readonly toggleTreeView = (): void => {
		this.view.treeView.choose(!this.treeView);
	};

	readonly #ignoresWhitespace = (): boolean =>
		this.view.diffPreferences.ignoreWhitespace.value;

	readonly #diffOptions = (): DiffRequestOptions =>
		this.view.diffPreferences.requestOptions(this.view.contentMode);

	openFind(): void {
		this.#find.open();
	}

	openFoundFile(found: string, purpose: FinderPurpose): void {
		const path = pathKey(found);
		if (this.files.diffs.open && !this.center.showsReview) this.wayBack.leave();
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
		this.files.navigation.cancelPress();
		this.files.closeAll();
		this.history.close();
		if (this.review.open) void this.reviewJumps.toCommit(oid);
		else void this.files.navigation.goTo(oid);
	};

	readonly followCommit = (oid: string): void => {
		if (this.review.open || this.history.version !== null) {
			this.showInGraph(oid);
		} else {
			void this.files.navigation.jumpTo(oid);
		}
	};

	readonly closeDiff = (): void => {
		this.files.close();
		this.history.close();
	};

	readonly showUncommitted = (): void => {
		this.files.clear();
		this.#openDetailPane();
	};

	readonly focusDraftSummary = async (): Promise<void> => {
		this.showUncommitted();
		await tick();
		await this.stagingPanel?.focusDraftSummary();
	};

	readonly editMessage: OpenMessageEditor = async (toEdit) =>
		this.messageEditor?.open(toEdit) ?? null;

	readonly #repository = (): string | null =>
		this.#gone ? null : this.view.repoPath;

	readonly #followLink = (oid: string): void => {
		if (!this.view.tabActive) return;

		if (this.center.showsRebase) void this.rebase.focus(oid);
		else this.followCommit(oid);
	};

	#commentsInFront(): readonly Thread[] {
		if (this.files.comparison.requested) return [];

		if (this.center.showsRebase) {
			const { diff, shownDetail } = this.rebase;
			if (diff.path) return this.rebaseReview.threads;

			return shownDetail ? this.review.notesOn(shownDetail.oid) : [];
		}

		if (this.files.diffs.path !== null) return this.diffReview.threads;

		const { oid, details } = this.files.commit;

		return oid && details.detail ? this.review.notesOn(details.detail.oid) : [];
	}

	#openDetailPane(): void {
		const detailPane = this.view.panes.detailPane;
		if (detailPane.collapsed) detailPane.setCollapsed(false);
	}

	#repoReview(): RepoReview {
		const view = this.view;
		return new RepoReview(view.repoPath, this.#scheduler, {
			tabActive: () => view.tabActive,
			window: view.windowReview,
			filter: () => this.reviewFilter,
			showsPanel: () => this.center.showsReview,
			onopening: () => this.wayBack.leave({ intoReview: true }),
			onclosed: () => this.wayBack.reviewClosed(),
		});
	}

	#reviewOf(
		diff: CommentedDiff,
		{ inReviewMode }: { readonly inReviewMode: () => boolean },
	): DiffReview {
		return new ReviewedDiff({
			review: this.review,
			diff,
			filter: () => this.reviewFilter,
			inReviewMode,
		});
	}

	#readWorkingTree(): WorkingTree {
		return new WorkingTree(this.view.repoPath, {
			scheduler: this.#scheduler,
			changes: this.changes,
			ignoresWhitespace: this.#ignoresWhitespace,
			onstatus: () => {
				this.view.tab.dirty = this.workingTree.dirty;
				this.files.staging.keepListed();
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
			tabActive: () => this.view.tabActive,
			dirty: () => this.workingTree.dirty,
		});
	}

	#fileHistory(): FileHistoryVisit {
		const history = new FileHistoryVisit({
			histories: new GitFileHistories(this.view.repoPath),
			diff: () => this.files.diffs.nameInHistory,
		});
		const reads = new CoalescedTask(this.#scheduler, () => history.readAgain());
		this.changes.follow("worktree", (start) => start(reads));
		onDestroy(() => reads.dispose());

		return history;
	}

	#centerView(): CenterView {
		return new CenterView({
			tabActive: () => this.view.tabActive,
			review: this.review,
			rebase: this.rebase,
			diffs: this.files.diffs,
			versionOpen: () => this.history.version !== null,
		});
	}

	#trackWayBack(): WayBack {
		return new WayBack({
			here: this.places.here,
			goTo: this.places.goTo,
			uncover: this.places.uncover,
			watchForMoves: () => this.files.navigation.watchForRequests(),
		});
	}

	#repoKeys(): RepoKeys {
		return new RepoKeys({
			tabActive: () => this.view.tabActive,
			center: this.center,
			files: this.files,
			history: this.history,
			wayBack: this.wayBack,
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
				this.files.diffs.open && !this.files.diffs.error
					? this.files.diffs.composerTarget
					: null,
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
			windowFocused: () => this.view.windowFocused,
			onserverreplaced: () => this.graphPages.forgetRevision(),
			readsAfter: (paths) => this.files.readsAfter(paths),
		});
	}

	#fileFinder(): FileFinderRequest {
		const comments = this.review.comments;
		return new FileFinderRequest({
			repository: this.#repository,
			available: (purpose) =>
				purpose === "history"
					? this.view.tabActive && !this.center.showsRebase
					: this.center.reviewVisible,
			review: () =>
				comments.revision === 0
					? null
					: {
							activeReviewId: comments.activeReviewId,
							shownReviewId: comments.shownReviewId,
						},
		});
	}

	#openFiles(loadDetailPanel: () => Promise<unknown>): OpenFiles {
		return new OpenFiles({
			scheduler: this.#scheduler,
			repository: this.#repository,
			options: this.#diffOptions,
			treeView: () => this.treeView,
			loadDetailPanel,
			pages: this.graphPages,
			workingTree: this.workingTree,
			mergePicks: this.view.tab.mergePicks,
			review: this.review,
			graph: () => this.graph,
			filtered: (section) => this.stagingPanel?.filteredFiles(section) ?? null,
			showsFiles: () =>
				this.view.tabActive &&
				!this.center.showsRebase &&
				!this.center.showsReview,
			openDetailPane: () => this.#openDetailPane(),
			onopencurrent: () => this.finder.close(),
			onjump: () => this.wayBack.leave(),
		});
	}

	#rebasePreview(): RebasePreview {
		return new RebasePreview({
			repository: this.#repository,
			options: this.#diffOptions,
			onopen: () => this.history.close(),
			onrewritten: () => this.files.closeRewritten(),
		});
	}

	#jumpsFromReview(): ReviewJumps {
		const review = this.review;
		return new ReviewJumps(this.#scheduler, {
			files: this.files,
			session: review.session,
			diff: () => this.diffView,
			reviewShown: (thread) =>
				review.open && review.comments.shownReviewId === thread.review_id,
			leaveReview: () => review.setOpen(false),
		});
	}

	#readerPlaces(): Places {
		return new Places({
			files: this.files,
			history: this.history,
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

	#followDiffOptions(): void {
		let read = untrack(this.#diffOptions);
		$effect(() => {
			const options = this.#diffOptions();
			if (sameData(options, read)) return;

			read = options;
			this.files.diffs.rereadAll();
			void this.rebase.diff.reread();
		});
	}

	#followIgnoredWhitespace(): void {
		let read = untrack(this.#ignoresWhitespace);
		$effect(() => {
			if (!this.view.tabActive) return;

			const ignoring = this.#ignoresWhitespace();
			if (ignoring === read) return;

			read = ignoring;
			untrack(() => void this.workingTree.refresh());
		});
	}

	#dispose(): void {
		this.#gone = true;
		this.changes.dispose();
		this.files.dispose();
	}
}
