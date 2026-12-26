import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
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
import { ThreadBuilder } from "./thread-builder.js";

export const COMMIT_A = "a".repeat(40);
export const COMMIT_B = "b".repeat(40);

export const TWO_COMMITS: SessionCommit[] = [
	aSessionCommit({ oid: COMMIT_A, summary: "first commit" }),
	aSessionCommit({ oid: COMMIT_B, summary: "second commit" }),
];

export const MAIN = makeRef({ short_name: "main", is_head: true });
export const ONE_ON_MAIN = [aSessionCommit({ oid: COMMIT_A, lane_ref: MAIN })];

export const NEEDS_ME = THREAD_PRESETS[1].filter;
export const SETTLED = THREAD_PRESETS[2].filter;

export function lineThread(
	id: string,
	text: string,
	commitOid = COMMIT_A,
): Thread {
	return new ThreadBuilder({
		id: aThreadId(id),
		text,
		cached_excerpt: "const x = 1;",
	})
		.onLines({
			commit_oid: commitOid,
			file_path: "src/main.ts",
			start_line: 10,
			end_line: 12,
		})
		.build();
}

export function commitThread(
	id: string,
	text: string,
	commitOid = COMMIT_A,
): Thread {
	return new ThreadBuilder({
		id: aThreadId(id),
		text,
		commit_oid: commitOid,
	}).build();
}

export function currentFileThread(id: string, text: string): Thread {
	return new ThreadBuilder({
		id: aThreadId(id),
		text,
		cached_excerpt: "const answer = 42;",
	})
		.pinnedTo({
			file_path: "src/untouched.ts",
			block: "const answer = 42;",
			start_line: 4,
		})
		.build();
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
	readonly lost?: Readonly<Record<string, CommentResolution["orphan_reason"]>>;
}

type Props = Partial<ComponentProps<typeof ReviewPanel>>;

export class ReviewPanelHost extends RepositoryReadHost {
	readonly store = new StoredReviews(this);
	#comments: ReviewComments | undefined;

	protected override install(): void {
		super.install();
		this.seedResponse("render_comment_preview", aMarkup(""));
		this.seedResponse("generate_review_doc", "# stub\n");
		this.seedResponse("create_review", aReviewId("created"));
		this.seedResponse("mark_replies_seen", 1);
		this.accepts(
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
	}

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

	holdsOnMain(...threads: readonly Thread[]): void {
		this.holds({ commits: ONE_ON_MAIN, threads });
	}

	get comments(): ReviewComments {
		this.#comments ??= openReviewComments();

		return this.#comments;
	}

	holdsNoReview(): void {
		this.holds({ commits: [], reviews: [], activeReviewId: null });
	}

	propsWith(props: Props = {}): ComponentProps<typeof ReviewPanel> {
		return reviewPanelProps({
			reviewComments: this.comments,
			headBranch: "main",
			...props,
		});
	}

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

	async pick(reviewId: ReviewId): Promise<void> {
		void this.comments.select(reviewId);
		await repliesShown();
	}

	async refresh(): Promise<void> {
		await this.comments.refresh();
		await repliesShown();
	}
}

export function resolutionOf(
	id: string,
	orphanReason: CommentResolution["orphan_reason"],
): CommentResolution {
	return { id: aThreadId(id), orphan_reason: orphanReason };
}
