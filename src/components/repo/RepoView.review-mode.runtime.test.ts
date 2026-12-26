import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { reviewScroll } from "../../__tests__/helpers/open-review-panel.js";
import {
	clickCommit,
	RepoViewHost,
} from "../../__tests__/helpers/repo-view-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import {
	ACTIVE,
	OTHER,
	TwoReviews,
} from "../../__tests__/helpers/two-reviews.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";

let host: RepoViewHost;

beforeEach(() => {
	host = RepoViewHost.untilTestEnds();
});

describe("RepoView in review mode", () => {
	it("gives the branches back when it ends", async () => {
		const view = await host.openRepository({ reviewActive: true });
		await screen.findByRole("navigation", { name: "Reviews" });

		await view.reviewing(false);

		expect(screen.getByTestId("branch-sidebar")).toBeVisible();
		expect(screen.queryByRole("navigation", { name: "Reviews" })).toBeNull();
	});

	it("leaves for the graph to show a commit's header jump", async () => {
		new TwoReviews(host);
		const view = await host.openRepository({ reviewActive: true });

		await fireEvent.click(
			await screen.findByRole("button", { name: "Jump to commit first" }),
		);

		expect(view.windowReview.open).toBe(false);
	});

	describe("when another review is shown", () => {
		let reviews: TwoReviews;

		beforeEach(async () => {
			reviews = new TwoReviews(host);
			await host.openRepository({ reviewActive: true });
			await screen.findByText(ACTIVE.note);
			await fireEvent.scroll(reviewScroll(), { target: { scrollTop: 120 } });
			await reviews.show(OTHER);
		});

		it("starts at its top", () => {
			expect(reviewScroll().scrollTop).toBe(0);
		});

		it("leaves the first one scrolled as it was", async () => {
			await reviews.show(ACTIVE);

			expect(reviewScroll().scrollTop).toBe(120);
		});
	});

	it("puts focus back on the thread a jump to code left from", async () => {
		const reviews = new TwoReviews(host);
		await host.openRepository({ reviewActive: true });
		await fireEvent.click(
			await screen.findByRole("button", { name: "Line 1" }),
		);
		await reviews.settle();
		// A browser takes focus off the hidden panel by the next frame, long
		// before anyone can press Close. jsdom does it on a timer of its own.
		await waitFor(() => expect(document.body).toHaveFocus());

		await fireEvent.click(
			await screen.findByRole("button", { name: "Close diff" }),
		);
		await reviews.settle();

		const threads = screen.getByRole("region", { name: "Review threads" });
		expect(within(threads).getByRole("article")).toHaveFocus();
	});

	it("takes the keys from the commit list when it starts", async () => {
		const reviews = new TwoReviews(host);
		const view = await host.openRepository();
		const commits = screen
			.getAllByTestId("commit-row")[0]
			.closest<HTMLElement>('[role="listbox"]');
		commits?.focus();
		expect(commits).toHaveFocus();

		await view.reviewing(true);
		await reviews.settle();

		expect(
			screen.getByRole("region", { name: "Review threads" }),
		).toContainElement(document.activeElement as HTMLElement);
	});

	it("keeps a reply half typed on one review while another is shown", async () => {
		const reviews = new TwoReviews(host);
		await host.openRepository({ reviewActive: true });
		await reviews.show(OTHER);
		await fireEvent.input(await screen.findByLabelText("Reply"), {
			target: { value: "half a reply" },
		});

		await reviews.show(ACTIVE);
		await reviews.show(OTHER);

		expect(await screen.findByLabelText("Reply")).toHaveValue("half a reply");
	});

	describe("the diff a thread opens", () => {
		it("draws the threads of the active review while it is shown", async () => {
			const reviews = new TwoReviews(host);
			await host.openRepository({ reviewActive: true });

			await reviews.openThread();

			expect(await reviews.cardInTheDiff()).toHaveTextContent(ACTIVE.note);
		});

		it("draws the threads of another live review while it is shown", async () => {
			const reviews = new TwoReviews(host);
			await host.openRepository({ reviewActive: true });
			await reviews.show(OTHER);

			await reviews.openThread();

			expect(await reviews.cardInTheDiff()).toHaveTextContent(OTHER.note);
		});

		it("draws the threads of an archived review while it is shown", async () => {
			const reviews = new TwoReviews(host, { otherArchived: true });
			await host.openRepository({ reviewActive: true });
			await fireEvent.click(
				await screen.findByRole("button", { name: "Archived 1" }),
			);
			await reviews.show(OTHER);

			await reviews.openThread();

			expect(await reviews.cardInTheDiff()).toHaveTextContent(OTHER.note);
		});

		it("draws the active review's threads again once review mode ends", async () => {
			const reviews = new TwoReviews(host);
			const view = await host.openRepository({ reviewActive: true });
			await reviews.show(OTHER);
			await reviews.openThread();

			await view.reviewing(false);
			await reviews.settle();

			expect(await reviews.cardInTheDiff()).toHaveTextContent(ACTIVE.note);
		});

		it("takes a comment while threads are hidden", async () => {
			const reviews = new TwoReviews(host);
			const view = await host.openRepository({ reviewActive: true });
			view.windowReview.hideThreads(true);

			await reviews.openThread();

			expect(
				await screen.findByRole("button", { name: "Comment File" }),
			).toBeVisible();
		});

		it("unfolds the done thread the jump was for", async () => {
			const reviews = new TwoReviews(host, { state: "done" });
			const view = await host.openRepository({ reviewActive: true });
			await fireEvent.click(
				await screen.findByRole("button", { name: "Expand commit" }),
			);
			await fireEvent.click(
				await screen.findByRole("button", { name: "Expand file" }),
			);

			await reviews.openThread();
			view.scheduler.drawFrame();

			const card = await reviews.cardInTheDiff();
			expect(
				await within(card).findByRole("button", { name: "Collapse thread" }),
			).toHaveAttribute("aria-expanded", "true");
		});

		describe("when the store cannot be read again", () => {
			const LOCKED = { code: "store", message: "database is locked" } as const;

			async function changeReviews(
				view: Awaited<ReturnType<typeof host.openRepository>>,
			): Promise<void> {
				await host.emit("reviews-changed", "/repo");
				view.scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
				await waitFor(() =>
					expect(toastsShown()).toContainEqual({
						message: expect.stringContaining(LOCKED.message),
						kind: "error",
					}),
				);
			}

			it("keeps the active review's threads", async () => {
				const reviews = new TwoReviews(host);
				const view = await host.openRepository({ reviewActive: true });
				await reviews.openThread();
				host.refuses("read_reviews", LOCKED);

				await changeReviews(view);

				expect(await reviews.cardInTheDiff()).toHaveTextContent(ACTIVE.note);
			});

			it("draws none of another review's threads", async () => {
				const reviews = new TwoReviews(host);
				const view = await host.openRepository({ reviewActive: true });
				await reviews.show(OTHER);
				await reviews.openThread();
				host.refuses("read_reviews", LOCKED);

				await changeReviews(view);

				await screen.findByRole("button", { name: "Close diff" });
				expect(screen.queryByRole("article")).toBeNull();
			});
		});
	});
});

describe("RepoView commit notes", () => {
	it("are hidden by the thread filter outside review mode too", async () => {
		new StoredReviews(host).seed("/repo", {
			review: aReview({ thread_count: 1 }),
			threads: [
				new ThreadBuilder({
					text: "done note",
					commit_oid: "first",
					state: "done",
				}).build(),
			],
			commits: [],
		});
		host.seedCommit("first");
		const view = await host.openRepository();
		view.windowReview.threadFilter = { states: ["open"], stale: true };

		await clickCommit("first");

		expect(await screen.findByText("done note")).not.toBeVisible();
	});
});
