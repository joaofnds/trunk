import { type AppEventSubscription, subscribeToAppEvent } from "./app-event.js";
import { type CoalescedTask, createCoalescedTask } from "./coalesced-task.js";
import type {
	Review,
	ReviewSnapshots,
	SessionCommit,
	Thread,
} from "./command-replies";
import { safeInvoke } from "./invoke.js";
import { subscribeToRepoChanges } from "./repo-change-subscription.js";
import {
	NO_SNAPSHOTS,
	type ReadFailure,
	type ReviewStoreRead,
	readReviewStore,
} from "./review-store-read.js";
import type { Scheduler } from "./scheduler.js";
import {
	SelectedReview,
	type SelectedReviewRequest,
} from "./selected-review.svelte.js";
import { ThreadStaleness } from "./thread-staleness.js";

export type ReviewReadState = "ready" | "pending" | "failed";

type RefreshScope = "full" | "refs";

interface ShownRead {
	readonly readState: ReviewReadState;
	readonly threads: Thread[];
	readonly commits: SessionCommit[];
}

/** Where the user's selection stood when a refresh began. */
interface SelectionAtStart {
	readonly choice: number;
	readonly request: SelectedReviewRequest | null;
}

/**
 * The single reactive source of truth for reviews and their threads, lifted to
 * RepoView and consumed by every surface (ReviewPanel, DiffPanel/diff views,
 * CommitDetail).
 *
 * Threads are a property of the code, not of which pane is open, so they live in
 * one place: one `reviews-changed` subscription, one re-fetch on change.
 */
export interface ReviewCommentsManager {
	/** Threads of the active review, where new comments land. */
	readonly threads: Thread[];
	/** Every review for this repo, with its derived state and thread count. */
	readonly reviews: Review[];
	readonly activeReviewId: string | null;
	/** The review new comments land in, or null while the list lacks it. */
	readonly activeReview: Review | null;
	/**
	 * The review the panel shows: the last selection until a list read begun
	 * with that selection proves it gone, else the active one. Selecting never
	 * moves where new comments land.
	 */
	readonly shownReviewId: string | null;
	readonly shownReview: Review | null;
	readonly shownThreads: Thread[];
	readonly shownCommits: SessionCommit[];
	/**
	 * Where the read behind shownThreads and shownCommits stands. Both are
	 * empty until it is ready.
	 */
	readonly shownReadState: ReviewReadState;
	/**
	 * The threads the review-mode diff draws: a picked review's once read, and
	 * the active review's even when another of its reads failed. An unresolved
	 * pick never draws another review's threads.
	 */
	readonly diffThreads: Thread[];
	readonly snapshots: ReviewSnapshots;
	/** True when this repo has threads to show. */
	readonly hasThreads: boolean;
	/** The commits in the active review, in the order the backend returned them. */
	readonly commits: SessionCommit[];
	/** Oids of the commits someone added, which drive the graph's in-review rail. */
	readonly oids: ReadonlySet<string>;
	/** Advances once per refresh that lands its reads, so consumers can follow. */
	readonly revision: number;
	/** Which repository inputs the accepted refresh changed. */
	readonly revisionScope: "full" | "refs";
	/** True when the thread read completed with a non-ambiguous active-review batch. */
	readonly threadsAuthoritative: boolean;
	/**
	 * A read failure worth showing, else null. Nothing here toasts it, because
	 * every open tab keeps one of these and would announce failures for tabs
	 * nobody is looking at. Whoever is on screen decides.
	 */
	readonly lastError: string | null;
	readonly totalCount: number;
	select(reviewId: string): Promise<void>;
	refresh(): Promise<void>;
	setActive(active: boolean): void;
	destroy(): void;
}

export class ReviewComments implements ReviewCommentsManager {
	threads = $state.raw<Thread[]>([]);
	reviews = $state.raw<Review[]>([]);
	activeReviewId = $state<string | null>(null);
	snapshots = $state.raw<ReviewSnapshots>(NO_SNAPSHOTS);
	commits = $state.raw<SessionCommit[]>([]);
	revision = $state(0);
	revisionScope = $state<RefreshScope>("full");
	threadsAuthoritative = $state(false);
	#selectedReviewId = $state<string | null>(null);
	#activeReadState = $state<ReviewReadState>("pending");
	#refreshFailure = $state.raw<ReadFailure | null>(null);

	readonly hasThreads = $derived(this.threads.length > 0);
	readonly totalCount = $derived(this.threads.length);
	readonly activeReview = $derived(this.#find(this.activeReviewId));
	readonly shownReviewId = $derived(
		this.#selectedReviewId ?? this.activeReviewId,
	);
	readonly shownReview = $derived(this.#find(this.shownReviewId));
	readonly oids: ReadonlySet<string> = $derived(
		new Set(this.commits.filter(({ picked }) => picked).map(({ oid }) => oid)),
	);
	readonly #selected: SelectedReview;
	readonly #shown = $derived.by(() => this.#shownRead());

	readonly #refresh: CoalescedTask;
	readonly #staleness: ThreadStaleness;
	readonly #reviewChanges: AppEventSubscription;
	readonly #stopRepoChanges: () => void;
	/** What the backend calls this repository in a `reviews-changed` event. */
	#canonicalPath: string | null = null;
	#closed = false;
	/** Tells a review picked again from one that stayed picked. */
	#choice = 0;
	#picking: { reviewId: string; done: Promise<void> } | null = null;
	#fullRefreshPending = true;
	#runningScope: RefreshScope | null = null;

	constructor(
		private readonly repoPath: string,
		scheduler: Scheduler,
	) {
		this.#selected = new SelectedReview(repoPath);
		this.#refresh = createCoalescedTask(scheduler, () => this.#readStore());
		this.#staleness = new ThreadStaleness(repoPath, scheduler, () => {
			this.#fullRefreshPending ||= this.#runningScope === "full";
			this.#refresh.invalidate();
		});
		this.#reviewChanges = this.#followReviews();
		this.#stopRepoChanges = this.#followRepository();

		this.refresh().catch((error) =>
			console.error("Review refresh failed", error),
		);
		this.#staleness.checkSoon();
	}

	get shownThreads(): Thread[] {
		return this.#shown.threads;
	}

	get shownCommits(): SessionCommit[] {
		return this.#shown.commits;
	}

	get shownReadState(): ReviewReadState {
		return this.#shown.readState;
	}

	get diffThreads(): Thread[] {
		return this.shownReviewId === this.activeReviewId
			? this.threads
			: this.#shown.threads;
	}

	get lastError(): string | null {
		const failure = this.#refreshFailure ?? this.#selected.failure;

		return failure?.worthShowing ? failure.message : null;
	}

	select(reviewId: string): Promise<void> {
		if (this.#picking?.reviewId === reviewId) return this.#picking.done;

		const pick = { reviewId, done: this.#choose(reviewId) };
		this.#picking = pick;
		return pick.done.finally(() => {
			if (this.#picking === pick) this.#picking = null;
		});
	}

	refresh(): Promise<void> {
		this.#fullRefreshPending = true;
		return this.#refresh.run();
	}

	setActive(active: boolean): void {
		this.#staleness.setActive(active);
	}

	destroy(): void {
		this.#closed = true;
		this.#selected.clear();
		this.#refresh.dispose();
		this.#staleness.close();
		this.#reviewChanges.stop();
		this.#stopRepoChanges();
	}

	#find(reviewId: string | null): Review | null {
		return this.reviews.find((review) => review.id === reviewId) ?? null;
	}

	#shownRead(): ShownRead {
		const { read } = this.#selected;
		const selected = read?.reviewId === this.shownReviewId ? read : null;
		if (selected?.readState === "pending") return unread("pending");

		if (this.shownReviewId !== this.activeReviewId)
			return selected?.readState === "ready"
				? selected
				: unread(selected?.readState ?? "pending");

		return this.#activeReadState === "ready"
			? { readState: "ready", threads: this.threads, commits: this.commits }
			: unread(this.#activeReadState);
	}

	/** A foreign commit the store poll cannot attribute comes without a path. An
	 *  event that names one is dropped until this repository's own is known. */
	#followReviews(): AppEventSubscription {
		const subscription = subscribeToAppEvent<string | null>(
			"reviews-changed",
			(changedPath) => {
				if (this.#canonicalPath === null) return;
				if (changedPath !== null && changedPath !== this.#canonicalPath) return;

				this.#fullRefreshPending = true;
				this.#refresh.invalidate();
			},
		);
		subscription.registered.catch((error: unknown) =>
			console.error("Review change listener failed", error),
		);

		return subscription;
	}

	#followRepository(): () => void {
		return subscribeToRepoChanges(this.repoPath, {
			includeRefs: true,
			run: async () => {
				await this.#staleness.check();
				if (!this.#closed) await this.refresh();
			},
			invalidate: (change) => this.#staleness.follow(change),
		});
	}

	#choose(reviewId: string): Promise<void> {
		const reselected = reviewId === this.shownReviewId;
		this.#choice += 1;
		if (this.#selectedReviewId !== reviewId) this.#selected.clear();
		this.#selectedReviewId = reviewId;
		if (
			reselected ||
			this.#refreshFailure !== null ||
			this.#canonicalPath === null ||
			this.#find(reviewId) === null
		)
			return this.refresh();

		if (reviewId !== this.activeReviewId) return this.#loadSelected(reviewId);

		return this.#activeReadState === "ready" && this.threadsAuthoritative
			? Promise.resolve()
			: this.refresh();
	}

	async #readStore(): Promise<void> {
		const scope = this.#fullRefreshPending ? "full" : "refs";
		this.#fullRefreshPending = false;
		this.#runningScope = scope;
		const start = {
			choice: this.#choice,
			request: this.#selected.latestRequest,
		};
		this.#selected.retry();
		if (this.#activeReadState === "failed") this.#activeReadState = "pending";

		await this.#learnCanonicalPath();
		if (this.#closed) return;

		const read = await readReviewStore(this.repoPath);
		if (this.#closed) return;

		const previousActiveId = this.activeReviewId;
		this.#show(read);
		await this.#settleSelection(read, start, previousActiveId);
		if (this.#closed) return;

		this.revisionScope = scope;
		this.revision += 1;
		this.#runningScope = null;
	}

	/** Asked again on every refresh until it answers, because without it this
	 *  repository's own writes never reach the panel. */
	async #learnCanonicalPath(): Promise<void> {
		if (this.#canonicalPath !== null) return;

		try {
			this.#canonicalPath = await safeInvoke("canonical_repo_path", {
				path: this.repoPath,
			});
		} catch (error) {
			console.error("Review repository path unread", error);
		}
	}

	#show(read: ReviewStoreRead): void {
		if (read.reviews !== null) this.reviews = read.reviews;
		this.activeReviewId = read.activeReviewId;
		this.snapshots = read.snapshots;
		this.threads = read.threads;
		this.threadsAuthoritative = read.threadsAuthoritative;
		this.commits = read.commits;
		this.#activeReadState = read.activeReviewFailed ? "failed" : "ready";
		this.#refreshFailure = read.failure;
	}

	/** Keeps the selection true to what the store now holds. */
	async #settleSelection(
		{ reviews }: ReviewStoreRead,
		start: SelectionAtStart,
		previousActiveId: string | null,
	): Promise<void> {
		const sameChoice = start.choice === this.#choice;
		const listed = this.#find(this.#selectedReviewId) !== null;
		if (sameChoice && reviews !== null && !listed)
			this.#selectedReviewId = null;

		const pick = this.#selectedReviewId;
		if (pick === null || pick === this.activeReviewId) {
			this.#settleOnActiveReview(start);
			return;
		}

		if (sameChoice && reviews === null) {
			this.#selected.fail(pick, this.#refreshFailure);
			return;
		}

		if (!listed) {
			this.#readAgainForNewPick();
			return;
		}

		if (sameChoice || pick === previousActiveId) await this.#loadSelected(pick);
	}

	/** A read of the picked review that began after this refresh did is newer than
	 *  what the refresh read for the same review. */
	#settleOnActiveReview(start: SelectionAtStart): void {
		const { latestRequest } = this.#selected;
		const newer = latestRequest !== null && latestRequest !== start.request;
		if (newer && latestRequest.reviewId === this.activeReviewId)
			this.#adoptSelectedAsActive();
		else this.#selected.clear();
	}

	/** The list this refresh read predates the pick, so only a later one can say
	 *  whether the picked review exists. */
	#readAgainForNewPick(): void {
		this.#fullRefreshPending = true;
		this.#refresh.invalidate();
	}

	async #loadSelected(reviewId: string): Promise<void> {
		await this.#selected.load(reviewId);
		this.#adoptSelectedAsActive();
	}

	/** Shows what the picked review's own read found when that review is the
	 *  active one by now. */
	#adoptSelectedAsActive(): void {
		const { read } = this.#selected;
		if (read?.readState !== "ready" || read.reviewId !== this.activeReviewId)
			return;

		this.threads = read.threads;
		this.threadsAuthoritative = true;
		this.commits = read.commits;
		this.#activeReadState = "ready";
	}
}

function unread(readState: ReviewReadState): ShownRead {
	return { readState, threads: [], commits: [] };
}
