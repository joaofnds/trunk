import { setImmediate } from "node:timers/promises";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { Review, SessionCommit, Thread } from "../../lib/command-replies";
import type { CommandName } from "../../lib/invoke.js";
import {
	createReviewComments,
	type ReviewCommentsManager,
} from "../../lib/review-comments.svelte.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { aSessionCommit } from "./session-commit-fixture.js";
import { aThread } from "./thread-fixture.js";

const REVIEW_COMMANDS = [
	"list_reviews",
	"get_active_review",
	"get_review_snapshots",
	"list_threads",
	"list_session_commits",
	"canonical_repo_path",
	"refresh_thread_staleness",
	"refresh_thread_ref_staleness",
] as const satisfies readonly CommandName[];

export type ReviewCommand = (typeof REVIEW_COMMANDS)[number];

/** Answers a command, or undefined to leave it to whatever answered it before.
 *  `reviewId` is undefined in a read of the active review. */
type Route = (cmd: ReviewCommand, reviewId: unknown) => unknown;

export const review: Review = {
	id: "REVIEW01",
	title: "Review 2026-08-12",
	state: "settled",
	visible_to_agent: false,
	archived: false,
	thread_count: 1,
	unresolved_count: 1,
	pending_count: 0,
	created_at: 0,
};
export const thread: Thread = aThread({
	id: "c1",
	text: "looks good",
	anchor: {
		commit_oid: "abc",
		file_path: "src/foo.ts",
		source: "Diff",
		side: "New",
		start_line: 10,
		end_line: 10,
	},
	commit_oid: "abc",
});
export const commits: SessionCommit[] = [
	aSessionCommit({ oid: "abc", short_oid: "abc", summary: "one" }),
];

export const other: Review = {
	...review,
	id: "REVIEW02",
	title: "Second pass",
};
export const otherThread = aThread({ id: "c2", review_id: other.id });
export const otherCommits: SessionCommit[] = [
	aSessionCommit({ oid: "def", short_oid: "def", summary: "two" }),
];

export const LOCKED = {
	code: "store",
	message: "database is locked",
} as const;

/** The repository at `/repo` and the reviews its store holds: one, holding one
 *  thread, until a test says otherwise. */
export class ReviewedRepo {
	readonly host = RepositoryReadHost.untilTestEnds();
	readonly #scheduler = new FakeScheduler();
	#route: Route = () => undefined;

	constructor() {
		for (const cmd of REVIEW_COMMANDS)
			this.host.answers(cmd, ({ reviewId }) => this.#route(cmd, reviewId));
		this.holds({});
	}

	/** Forgets every answer given so far and holds one review with one thread,
	 *  apart from what `replies` says. */
	holds(replies: Partial<Record<ReviewCommand, unknown>>): void {
		const all: Record<ReviewCommand, unknown> = {
			list_reviews: [review],
			get_active_review: review.id,
			get_review_snapshots: {
				working_tree_snapshot: "wt1",
				index_snapshot: null,
			},
			list_threads: [thread],
			list_session_commits: commits,
			canonical_repo_path: "/repo",
			refresh_thread_staleness: 0,
			refresh_thread_ref_staleness: 0,
			...replies,
		};
		this.#route = (cmd) => all[cmd];
	}

	/** Holds `review`, which is active, and `other`. */
	holdsTwoReviews(): void {
		this.holds({ list_reviews: [review, other] });
		this.answers((cmd, reviewId) => {
			if (reviewId !== other.id) return undefined;
			if (cmd === "list_threads") return [otherThread];
			if (cmd === "list_session_commits") return otherCommits;
			return undefined;
		});
	}

	/** Answers with `route` from now on, ahead of what answered before. */
	answers(route: Route): void {
		const before = this.#route;
		this.#route = (cmd, reviewId) =>
			route(cmd, reviewId) ?? before(cmd, reviewId);
	}

	/** Every later `command` fails with `reason`. */
	refuses(command: ReviewCommand, reason: unknown): void {
		this.answers((cmd) =>
			cmd === command ? Promise.reject(reason) : undefined,
		);
	}

	/** Opens the repository's reviews and reads them. */
	async open(path = "/repo"): Promise<ReviewCommentsManager> {
		const manager = createReviewComments(path, this.#scheduler);
		onTestFinished(() => manager.destroy());
		await this.settle();

		return manager;
	}

	/** Fires what is waiting on the clock and lets the answers on their way land. */
	async settle(): Promise<void> {
		this.#scheduler.flush();
		await setImmediate();
	}

	async reviewsChanged(repo: string | null): Promise<void> {
		await this.host.emit("reviews-changed", repo);
	}

	async filesChanged(repo: string): Promise<void> {
		await this.host.emitRepoChanged({ repo, paths: [] });
	}
}
