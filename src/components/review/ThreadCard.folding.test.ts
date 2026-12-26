import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	lineComment,
	linesTenAndEleven,
	showInlineThread,
	showThread,
} from "../../__tests__/helpers/review/thread-card.js";
import { aReplyId } from "../../__tests__/helpers/review-ids.js";
import {
	aReply,
	aStateChange,
} from "../../__tests__/helpers/thread-fixture.js";
import { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import ThreadCard from "./ThreadCard.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

function headerBackground(): Element {
	const background = document.querySelector("[data-fold-hit-area]");
	if (!background) throw new Error("no header folds the card");

	return background;
}

function expectFolded() {
	expect(screen.getByRole("button", { name: "Expand thread" })).toHaveAttribute(
		"aria-expanded",
		"false",
	);
	expect(
		screen.queryByRole("textbox", { name: "Reply" }),
	).not.toBeInTheDocument();
}

describe(ThreadCard, () => {
	describe("folding", () => {
		describe.each([
			{ place: "panel", show: showThread },
			{ place: "diff", show: showInlineThread },
		])("in the $place", ({ show }) => {
			it("folds to its header", async () => {
				show(lineComment.build());

				await press("Collapse thread");

				expectFolded();
			});

			it.each(["done", "dismissed"] as const)(
				"starts a %s thread folded",
				(state) => {
					show(lineComment.with({ state }).build());

					expectFolded();
				},
			);
		});

		it("folds from a press anywhere on its header", async () => {
			showThread(lineComment.build());

			await fireEvent.click(headerBackground());

			expectFolded();
		});

		it("opens from a press anywhere on its header", async () => {
			showThread(lineComment.with({ state: "done" }).build());

			await fireEvent.click(headerBackground());

			expect(
				screen.getByRole("textbox", { name: "Reply" }),
			).toBeInTheDocument();
		});

		it("stays open under a press on its header's actions", async () => {
			host.accepts("set_thread_state");
			showThread(lineComment.build());

			await press("Dismiss");

			expect(
				screen.getByRole("textbox", { name: "Reply" }),
			).toBeInTheDocument();
		});

		it("folds once the thread is settled", async () => {
			const { rerender } = showThread(lineComment.build());

			await rerender({ thread: lineComment.with({ state: "done" }).build() });

			expectFolded();
		});

		it("folds with every card that shares its folds", async () => {
			const folds = new ThreadFolds();
			showInlineThread(lineComment.build(), { folds });
			showInlineThread(lineComment.build(), { folds });
			const [first] = screen.getAllByRole("button", {
				name: "Collapse thread",
			});

			await fireEvent.click(first);

			expect(
				screen.getAllByRole("button", { name: "Expand thread" }),
			).toHaveLength(2);
		});

		it("forgets a fold made while the text filter was on", async () => {
			const { rerender } = showThread(lineComment.build(), {
				searchQuery: "null check",
			});
			await press("Collapse thread");

			await rerender({ searchQuery: "" });

			expect(
				screen.getByRole("button", { name: "Collapse thread" }),
			).toBeInTheDocument();
		});

		it("keeps a long excerpt open across a fold", async () => {
			showThread(
				lineComment
					.with({ cached_excerpt: "+line\n".repeat(11).trimEnd() })
					.onLines({ ...linesTenAndEleven, start_line: 1, end_line: 11 })
					.build(),
			);
			await press("Show 1 more line");

			await press("Collapse thread");
			await press("Expand thread");

			expect(
				screen.getByRole("button", { name: "Show fewer lines" }),
			).toBeInTheDocument();
		});
	});

	describe("what its header says", () => {
		it("peeks at the comment's plain text while folded", () => {
			showThread(
				lineComment
					.with({ state: "done", text: "needs a `null` check\n\nhere" })
					.build(),
			);

			expect(screen.getByRole("banner")).toHaveTextContent(
				"needs a null check here",
			);
		});

		it("counts the replies while folded", () => {
			showThread(
				lineComment
					.with({
						state: "done",
						replies: [
							aReply({ id: aReplyId("r1") }),
							aReply({ id: aReplyId("r2") }),
						],
					})
					.build(),
			);

			expect(screen.getByRole("banner")).toHaveTextContent("2 replies");
		});

		const claimedTwice = {
			replies: [aReply({ id: aReplyId("r1") })],
			history: [
				aStateChange({ state: "addressed", channel: "agent" }),
				aStateChange({ state: "open", channel: "human" }),
				aStateChange({ state: "addressed", channel: "agent" }),
			],
		};

		it("sums up the latest state change while open", () => {
			showThread(lineComment.with(claimedTwice).build());

			expect(screen.getByRole("banner")).toHaveTextContent(
				/Agent marked addressed · /,
			);
		});

		it("sums up the latest state change in place of the replies while folded", () => {
			showThread(lineComment.with({ ...claimedTwice, state: "done" }).build());

			const header = screen.getByRole("banner");
			expect(header).toHaveTextContent(/Agent marked addressed · /);
			expect(header).not.toHaveTextContent("1 reply");
		});
	});
});
