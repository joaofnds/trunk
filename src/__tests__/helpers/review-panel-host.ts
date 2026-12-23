import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { onTestFinished } from "vitest";
import ReviewPanel from "../../components/ReviewPanel.svelte";
import type {
	CommentResolution,
	Review,
	SessionCommit,
	Thread,
} from "../../lib/command-replies.js";
import { THREAD_PRESETS } from "../../lib/review-filter.js";
import { _resetToasts } from "../../lib/toast.svelte.js";
import { makeRef } from "./factories.js";
import { createFakeReviewComments } from "./fake-review-comments.svelte.js";
import { aMarkup } from "./markup.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { aReview, FIXTURE_REVIEW_ID } from "./review-fixture.js";
import { reviewPanelProps } from "./review-props.js";
import { aSessionCommit } from "./session-commit-fixture.js";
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
		id,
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
	return aThread({ id, text, commit_oid: commitOid });
}

/** A comment on line 4 of `src/untouched.ts` as it is now. */
export function currentFileThread(id: string, text: string): Thread {
	return aThread({
		id,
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

interface StoredReview {
	readonly commits?: SessionCommit[];
	readonly threads?: Thread[];
	readonly reviews?: Review[];
	readonly activeReviewId?: string | null;
	readonly otherReviews?: Record<
		string,
		{ threads: Thread[]; commits: SessionCommit[] }
	>;
	/** Why the code a thread cites cannot be found, for each thread that lost it. */
	readonly lost?: Record<string, CommentResolution["reason"]>;
}

type Props = Partial<ComponentProps<typeof ReviewPanel>>;

/** The machine a review panel runs on, and the review the panel reads there. */
export class ReviewPanelHost extends RepositoryReadHost {
	readonly comments = createFakeReviewComments();

	static override untilTestEnds(): ReviewPanelHost {
		_resetToasts();
		const host = new ReviewPanelHost();
		host.install();
		onTestFinished(() => host.dispose());
		host.seedResponse("render_comment_preview", aMarkup(""));
		host.seedResponse("generate_review_doc", "# stub\n");
		host.accepts(
			"add_commit_thread",
			"add_reply",
			"archive_review",
			"create_review",
			"delete_reply",
			"delete_thread",
			"edit_reply",
			"edit_thread",
			"mark_replies_seen",
			"rename_review",
			"send_review",
			"set_active_review",
			"set_thread_state",
			"unarchive_review",
		);

		return host;
	}

	/** Puts a review in the store, active, its two commits without a comment and
	 *  every comment held back unless `stored` says otherwise. */
	holds(stored: StoredReview = {}): void {
		const threads = stored.threads ?? [];
		this.comments.seed({
			commits: stored.commits ?? TWO_COMMITS,
			threads,
			otherReviews: stored.otherReviews ?? {},
			reviews: stored.reviews ?? [
				aReview({
					thread_count: threads.length,
					pending_count: threads.length,
				}),
			],
			activeReviewId:
				stored.activeReviewId === undefined
					? FIXTURE_REVIEW_ID
					: stored.activeReviewId,
		});
		this.comments.refresh();

		this.seedResponse(
			"resolve_threads",
			threads.map(({ id }) => resolutionOf(id, stored.lost?.[id] ?? null)),
		);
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

	async open(props: Props = {}, context = new Map<symbol, unknown>()) {
		const view = render(ReviewPanel, { props: this.propsWith(props), context });
		await repliesShown();

		return view;
	}

	/** Shows the review `reviewId`, as picking it in the reviews list does. */
	async show(reviewId: string): Promise<void> {
		await this.comments.select(reviewId);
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
	return { id, resolvable: reason === null, reason };
}
