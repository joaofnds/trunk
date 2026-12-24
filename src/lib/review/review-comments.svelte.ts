import {
	type AppEventSubscription,
	subscribeToAppEvent,
} from "../app-event.js";
import { CoalescedTask } from "../coalesced-task.js";
import type {
	RepositoryReviews,
	Review,
	ReviewContents,
	ReviewSnapshots,
	SessionCommit,
	Thread,
} from "../command-replies";
import type { ReviewId } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";
import { subscribeToRepoChanges } from "../repo-change-subscription.js";
import type { Scheduler } from "../scheduler.js";
import {
	NO_SNAPSHOTS,
	type ReadFailure,
	readReviews,
	type StoreRead,
} from "./review-store-read.js";
import {
	SelectedReview,
	type SelectedReviewRequest,
} from "./selected-review.svelte.js";
import { ThreadStaleness } from "./thread-staleness.js";

type ReviewReadState = "ready" | "pending" | "failed";

type RefreshScope = "full" | "refs";

interface ShownRead {
	readonly readState: ReviewReadState;
	readonly threads: readonly Thread[];
	readonly commits: readonly SessionCommit[];
}

interface SelectionAtStart {
	readonly choice: number;
	readonly request: SelectedReviewRequest | null;
}

/** A read that fails says nothing about the reviews, so what an earlier one
 *  found stays. */
interface StoreContents {
	readonly reviews: readonly Review[];
	readonly active: ReviewContents | null;
	readonly snapshots: ReviewSnapshots;
	readonly readState: ReviewReadState;
	readonly failure: ReadFailure | null;
}

const UNREAD_STORE: StoreContents = {
	reviews: [],
	active: null,
	snapshots: NO_SNAPSHOTS,
	readState: "pending",
	failure: null,
};

export class ReviewComments {
	#store = $state.raw(UNREAD_STORE);
	#selectedReviewId = $state<ReviewId | null>(null);
	#revision = $state(0);
	#revisionScope = $state<RefreshScope>("full");

	readonly threads: readonly Thread[] = $derived(
		this.#store.active?.threads ?? [],
	);
	readonly threadsAuthoritative = $derived(this.#store.readState === "ready");
	readonly reviews = $derived(this.#store.reviews);
	readonly activeReviewId = $derived(this.#store.active?.review_id ?? null);
	readonly activeReview = $derived(this.#find(this.activeReviewId));
	readonly snapshots = $derived(this.#store.snapshots);
	readonly commits: readonly SessionCommit[] = $derived(
		this.#store.active?.commits ?? [],
	);
	readonly oids: ReadonlySet<string> = $derived(
		new Set(this.commits.filter(({ picked }) => picked).map(({ oid }) => oid)),
	);
	/** The last selection stands until a list read begun with that selection
	 *  proves it gone. Selecting never moves where new comments land. */
	readonly shownReviewId = $derived(
		this.#selectedReviewId ?? this.activeReviewId,
	);
	readonly shownReview = $derived(this.#find(this.shownReviewId));
	readonly #selected: SelectedReview;
	readonly #shown = $derived.by(() => this.#shownRead());

	readonly #refresh: CoalescedTask;
	readonly #staleness: ThreadStaleness;
	readonly #reviewChanges: AppEventSubscription;
	readonly #stopRepoChanges: () => void;
	#canonicalPath: string | null = null;
	#closed = false;
	#choice = 0;
	#picking: { reviewId: ReviewId; done: Promise<void> } | null = null;
	#fullRefreshPending = true;
	#runningScope: RefreshScope | null = null;

	constructor(
		private readonly repoPath: string,
		scheduler: Scheduler,
	) {
		this.#selected = new SelectedReview(repoPath);
		this.#refresh = new CoalescedTask(scheduler, () => this.#readStore());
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

	get shownThreads(): readonly Thread[] {
		return this.#shown.threads;
	}

	get shownCommits(): readonly SessionCommit[] {
		return this.#shown.commits;
	}

	get shownReadState(): ReviewReadState {
		return this.#shown.readState;
	}

	/** An unresolved pick never draws another review's threads. */
	get diffThreads(): readonly Thread[] {
		return this.shownReviewId === this.activeReviewId
			? this.threads
			: this.#shown.threads;
	}

	get revision(): number {
		return this.#revision;
	}

	get revisionScope(): RefreshScope {
		return this.#revisionScope;
	}

	/** Nothing here toasts it, because every open tab keeps one of these and
	 *  would announce failures for tabs nobody is looking at. */
	get lastError(): string | null {
		const failure = this.#store.failure ?? this.#selected.failure;

		return failure?.worthShowing ? failure.message : null;
	}

	select(reviewId: ReviewId): Promise<void> {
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

	#find(reviewId: ReviewId | null): Review | null {
		return this.reviews.find((review) => review.id === reviewId) ?? null;
	}

	#shownRead(): ShownRead {
		const read = this.#selected.read;
		const selected = read?.reviewId === this.shownReviewId ? read : null;
		if (selected?.readState === "pending") return unread("pending");

		if (this.shownReviewId !== this.activeReviewId) {
			return selected?.readState === "ready"
				? { readState: "ready", ...selected.contents }
				: unread(selected?.readState ?? "pending");
		}

		return this.#store.readState === "ready"
			? { readState: "ready", threads: this.threads, commits: this.commits }
			: unread(this.#store.readState);
	}

	/** A foreign commit the store poll cannot attribute comes without a path.
	 *  An event that names one is dropped until this repository's own is
	 *  known. */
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

	#choose(reviewId: ReviewId): Promise<void> {
		const reselected = reviewId === this.shownReviewId;
		this.#choice += 1;
		if (this.#selectedReviewId !== reviewId) this.#selected.clear();
		this.#selectedReviewId = reviewId;
		if (
			reselected ||
			this.#store.failure !== null ||
			this.#canonicalPath === null ||
			this.#find(reviewId) === null
		) {
			return this.refresh();
		}

		if (reviewId !== this.activeReviewId) return this.#loadSelected(reviewId);

		return this.#store.readState === "ready"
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
		if (this.#store.readState === "failed") {
			this.#store = { ...this.#store, readState: "pending" };
		}

		await this.#learnCanonicalPath();
		if (this.#closed) return;

		const read = await readReviews(this.repoPath);
		if (this.#closed) return;

		const previousActiveId = this.activeReviewId;
		this.#show(read);
		await this.#settleSelection(read, start, previousActiveId);
		if (this.#closed) return;

		this.#revisionScope = scope;
		this.#revision += 1;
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

	#show(read: StoreRead<RepositoryReviews>): void {
		this.#store =
			"failure" in read
				? { ...this.#store, readState: "failed", failure: read.failure }
				: { ...read.found, readState: "ready", failure: null };
	}

	async #settleSelection(
		read: StoreRead<RepositoryReviews>,
		start: SelectionAtStart,
		previousActiveId: ReviewId | null,
	): Promise<void> {
		const failed = "failure" in read;
		const sameChoice = start.choice === this.#choice;
		const listed = this.#find(this.#selectedReviewId) !== null;
		if (sameChoice && !failed && !listed) this.#selectedReviewId = null;

		const pick = this.#selectedReviewId;
		if (pick === null || pick === this.activeReviewId) {
			this.#settleOnActiveReview(start);
			return;
		}

		if (sameChoice && failed) {
			this.#selected.fail(pick, read.failure);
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
		const latestRequest = this.#selected.latestRequest;
		const newer = latestRequest !== null && latestRequest !== start.request;
		if (newer && latestRequest.reviewId === this.activeReviewId) {
			this.#adoptSelectedAsActive();
		} else {
			this.#selected.clear();
		}
	}

	/** The list this refresh read predates the pick, so only a later one can say
	 *  whether the picked review exists. */
	#readAgainForNewPick(): void {
		this.#fullRefreshPending = true;
		this.#refresh.invalidate();
	}

	async #loadSelected(reviewId: ReviewId): Promise<void> {
		await this.#selected.load(reviewId);
		this.#adoptSelectedAsActive();
	}

	#adoptSelectedAsActive(): void {
		const read = this.#selected.read;
		if (read?.readState !== "ready" || read.reviewId !== this.activeReviewId) {
			return;
		}

		this.#store = {
			...this.#store,
			active: read.contents,
			readState: "ready",
		};
	}
}

function unread(readState: ReviewReadState): ShownRead {
	return { readState, threads: [], commits: [] };
}
