import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { onTestFinished } from "vitest";
import ReviewPanel from "../../components/review/ReviewPanel.svelte";
import type {
	CommentResolution,
	Review,
	ReviewId,
	SessionCommit,
	Thread,
} from "../../lib/command-replies.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import { THREAD_PRESETS } from "../../lib/review/review-filter.js";
import { clockContext } from "./clock-context.js";
import { makeRef } from "./factories.js";
import { aMarkup } from "./markup.js";
import { openReviewComments } from "./open-review-comments.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { aReview, FIXTURE_REVIEW_ID } from "./review-fixture.js";
import { aReviewId, aThreadId } from "./review-ids.js";
import { reviewPanelProps } from "./review-props.js";
import { aSessionCommit } from "./session-commit-fixture.js";
import { StoredReviews } from "./stored-reviews.js";
import { aThread } from "./thread-fixture.js";

// jsdom lays nothing out, so it has no scrollIntoView for the panel to call.
Element.prototype.scrollIntoView ??= () => {};

export const COMMIT_A = "a".repeat(40);
export const COMMIT_B = "b".repeat(40);

/** The two commits a review holds unless a test says otherwise. */
export const TWO_COMMITS: SessionCommit[] = [
	aSessionCommit({ oid: COMMIT_A, summary: "first commit" }),
	aSessionCommit({ oid: COMMIT_B, summary: "second commit" }),
];

export const MAIN = makeRef({ short_name: "main", is_head: true });
/** `COMMIT_A` alone, on the checked-out branch. */
export const ONE_ON_MAIN = [aSessionCommit({ oid: COMMIT_A, lane_ref: MAIN })];

export const NEEDS_ME = THREAD_PRESETS[1].filter;
export const SETTLED = THREAD_PRESETS[2].filter;

/** A comment on lines 10 to 12 of `src/main.ts` in `commitOid`'s diff. */
export function lineThread(
	id: string,
	text: string,
	commitOid = COMMIT_A,
): Thread {
	return aThread({
		id: aThreadId(id),
		text,
		anchor: {
			commit_oid: commitOid,
			file_path: "src/main.ts",
			source: "Diff",
			side: "New",
			start_line: 10,
			end_line: 12,
		},
		cached_excerpt: "const x = 1;",
	});
}

/** A comment on the whole of `commitOid`. */
export function commitThread(
	id: string,
	text: string,
	commitOid = COMMIT_A,
): Thread {
	return aThread({ id: aThreadId(id), text, commit_oid: commitOid });
}

/** A comment on line 4 of `src/untouched.ts` as it is now. */
export function currentFileThread(id: string, text: string): Thread {
	return aThread({
		id: aThreadId(id),
		text,
		content_pin: {
			file_path: "src/untouched.ts",
			block: "const answer = 42;",
			ordinal: 0,
			start_line: 4,
			end_line: 4,
		},
		cached_excerpt: "const answer = 42;",
	});
}

export function done(thread: Thread): Thread {
	return { ...thread, state: "done", allowed_transitions: ["open"] };
}

interface PanelReviews {
	readonly commits?: readonly SessionCommit[];
	readonly threads?: readonly Thread[];
	readonly reviews?: readonly Review[];
	readonly activeReviewId?: ReviewId | null;
	readonly otherReviews?: Readonly<
		Record<
			string,
			{
				readonly threads: readonly Thread[];
				readonly commits: readonly SessionCommit[];
			}
		>
	>;
	/** Why the code a thread cites cannot be found, for each thread that lost it. */
	readonly lost?: Readonly<Record<string, CommentResolution["reason"]>>;
}

type Props = Partial<ComponentProps<typeof ReviewPanel>>;

/** The machine a review panel runs on, and the review the panel reads there. */
export class ReviewPanelHost extends RepositoryReadHost {
	readonly store = new StoredReviews(this);
	#comments: ReviewComments | undefined;

	static override untilTestEnds(): ReviewPanelHost {
		const host = new ReviewPanelHost();
		host.install();
		onTestFinished(() => host.dispose());
		host.seedResponse("render_comment_preview", aMarkup(""));
		host.seedResponse("generate_review_doc", "# stub\n");
		host.seedResponse("create_review", aReviewId("created"));
		host.seedResponse("mark_replies_seen", 1);
		host.accepts(
			"add_commit_thread",
			"add_reply",
			"archive_review",
			"delete_reply",
			"delete_thread",
			"edit_reply",
			"edit_thread",
			"rename_review",
			"send_review",
			"set_thread_state",
			"unarchive_review",
		);

		return host;
	}

	/** Puts a review in the store, active, its two commits without a comment and
	 *  every comment held back unless `stored` says otherwise. */
	holds(stored: PanelReviews = {}): void {
		const {
			commits = TWO_COMMITS,
			threads = [],
			otherReviews = {},
			activeReviewId = FIXTURE_REVIEW_ID,
			reviews = [
				aReview({
					thread_count: threads.length,
					pending_count: threads.length,
				}),
			],
		} = stored;
		this.store.hold(
			"/repo",
			reviews.map((review) => ({
				review,
				...(review.id === activeReviewId
					? { threads, commits }
					: (otherReviews[review.id] ?? { threads: [], commits: [] })),
			})),
			activeReviewId,
		);

		this.seedResponse(
			"resolve_threads",
			threads.map(({ id }) => resolutionOf(id, stored.lost?.[id] ?? null)),
		);
	}

	/** Puts a review of `COMMIT_A` alone in the store, with `threads` on it. */
	holdsOnMain(...threads: readonly Thread[]): void {
		this.holds({ commits: ONE_ON_MAIN, threads });
	}

	/** The reviews the panel shows, first read when a test asks for them. */
	get comments(): ReviewComments {
		this.#comments ??= openReviewComments();

		return this.#comments;
	}

	holdsNoReview(): void {
		this.holds({ commits: [], reviews: [], activeReviewId: null });
	}

	/** What a panel over this review is given. A test that opens it twice passes both
	 *  the same. */
	propsWith(props: Props = {}): ComponentProps<typeof ReviewPanel> {
		return reviewPanelProps({
			reviewComments: this.comments,
			headBranch: "main",
			...props,
		});
	}

	/** Opens the panel once the tab has read its reviews, as far as they answer. */
	async open(props: Props = {}, context: Iterable<[symbol, unknown]> = []) {
		const given = this.propsWith(props);
		await repliesShown();
		const view = render(ReviewPanel, {
			props: given,
			context: new Map([...clockContext(), ...context]),
		});
		await repliesShown();

		return view;
	}

	/** Picks the review `reviewId`, as the reviews list does. */
	async pick(reviewId: ReviewId): Promise<void> {
		void this.comments.select(reviewId);
		await repliesShown();
	}

	/** Publishes what the store holds now to the open panel. */
	async refresh(): Promise<void> {
		await this.comments.refresh();
		await repliesShown();
	}
}

export function resolutionOf(
	id: string,
	reason: CommentResolution["reason"],
): CommentResolution {
	return { id: aThreadId(id), resolvable: reason === null, reason };
}
