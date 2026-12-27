import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	LOOKING,
	markedSeen,
	openLooking,
} from "../../__tests__/helpers/review/marked-seen.js";
import {
	answerOn,
	cardOf,
	replyReading,
	scrollDownTo,
	scrollIntoView,
	scrollIntoViewByAPixel,
	scrollOutOfView,
	scrollToTheEdge,
} from "../../__tests__/helpers/review/replies-in-view.js";
import {
	answered,
	answeredOnFile,
	anUnseenAnswer,
	seen,
} from "../../__tests__/helpers/review/unread-answers.js";
import { aReplyId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	done,
	ReviewPanelHost,
	SETTLED,
} from "../../__tests__/helpers/review-panel-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { aReply } from "../../__tests__/helpers/thread-fixture.js";
import { BAR_HEIGHT } from "../../lib/chrome-heights.js";
import type { CommandError } from "../../lib/command-replies.js";
import { dismissToast, toasts } from "../../lib/toast.svelte.js";
import ReviewPanel from "./ReviewPanel.svelte";

const BUSY: CommandError = { code: "store", message: "store is busy" };
const READ_ONLY: CommandError = {
	code: "store",
	message: "store is read-only",
};

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

describe(ReviewPanel, () => {
	describe("an unseen reply the user can see", () => {
		it("is marked seen", async () => {
			await openLooking(host, answered("c1"));

			await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));

			expect(host.sent("mark_replies_seen")).toEqual([
				{ path: "/repo", ids: ["c1-answer"] },
			]);
		});

		it("is marked with every other one in view", async () => {
			const thread = answered("c1");
			await openLooking(host, {
				...thread,
				replies: [...thread.replies, anUnseenAnswer("later", "a later answer")],
			});

			await scrollIntoView(
				cardOf(aThreadId("c1")),
				answerOn(aThreadId("c1")),
				replyReading("a later answer"),
			);

			expect(markedSeen(host)).toEqual(["c1-answer", "later"]);
		});

		it("is marked once though it leaves and comes back before the store answers", async () => {
			await openLooking(host, answered("c1"));
			await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));
			await scrollOutOfView(answerOn(aThreadId("c1")));

			await scrollIntoView(answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual(["c1-answer"]);
		});

		it("is marked when it arrives while its card is in view", async () => {
			await openLooking(host, { ...answered("c1"), replies: [] });
			await scrollIntoView(cardOf(aThreadId("c1")));
			host.holdsOnMain(answered("c1"));
			await host.refresh();

			await scrollIntoView(answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual(["c1-answer"]);
		});

		it("is marked as soon as one pixel of it is in view", async () => {
			await openLooking(host, answered("c1"));
			await scrollIntoView(cardOf(aThreadId("c1")));
			await scrollToTheEdge(answerOn(aThreadId("c1")));

			await scrollIntoViewByAPixel(answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual(["c1-answer"]);
		});
	});

	describe("an unseen reply the user cannot see", () => {
		it("stays unread while only its card's header is in view", async () => {
			await openLooking(host, answered("c1"));

			await scrollIntoView(cardOf(aThreadId("c1")));

			expect(markedSeen(host)).toEqual([]);
		});

		it("stays unread while it only touches the panel's edge", async () => {
			await openLooking(host, answered("c1"));
			await scrollIntoView(cardOf(aThreadId("c1")));

			await scrollToTheEdge(answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual([]);
		});

		it("stays unread in a commit folded under its bar", async () => {
			await openLooking(host, answered("c1"));
			await press("Collapse commit");

			await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual([]);
		});

		it.each([
			{ hidden: "the window has no focus", props: { windowFocused: false } },
			{ hidden: "another tab is in front", props: { keysActive: false } },
			{ hidden: "a diff covers the panel", props: { shown: false } },
			{ hidden: "the filter hides it", props: { threadFilter: SETTLED } },
		])("stays unread while $hidden", async ({ props }) => {
			host.holdsOnMain(answered("c1"));
			await host.open({ ...LOOKING, ...props });

			await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual([]);
		});

		it.each([
			{ back: "the window regains focus", props: { windowFocused: false } },
			{ back: "its tab comes to the front", props: { keysActive: false } },
			{ back: "the diff over the panel closes", props: { shown: false } },
		])("is marked once $back", async ({ props }) => {
			host.holdsOnMain(answered("c1"));
			const view = await host.open({ ...LOOKING, ...props });
			await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));

			await view.rerender(host.propsWith(LOOKING));
			await repliesShown();

			expect(markedSeen(host)).toEqual(["c1-answer"]);
		});

		it("is marked once the window regains focus after a refresh", async () => {
			host.holdsOnMain(answered("c1"));
			const view = await host.open({ windowFocused: false });
			await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));
			await host.refresh();

			await view.rerender(LOOKING);
			await repliesShown();

			expect(markedSeen(host)).toEqual(["c1-answer"]);
		});
	});

	describe("an unseen reply under the sticky bars", () => {
		const BELOW_COMMIT_BAR = 2 * BAR_HEIGHT + 1;
		const BELOW_FILE_BAR = 3 * BAR_HEIGHT + 1;

		it("is marked on a whole-commit note once it clears the branch and commit bars", async () => {
			await openLooking(host, answered("n1"));
			await scrollIntoView(cardOf(aThreadId("n1")));

			await scrollDownTo(BELOW_COMMIT_BAR, answerOn(aThreadId("n1")));

			expect(markedSeen(host)).toEqual(["n1-answer"]);
		});

		it("stays unread on a file's thread at a height that shows a note's", async () => {
			await openLooking(host, answered("n1"), answeredOnFile("f1"));
			await scrollIntoView(cardOf(aThreadId("n1")), cardOf(aThreadId("f1")));

			await scrollDownTo(
				BELOW_COMMIT_BAR,
				answerOn(aThreadId("n1")),
				answerOn(aThreadId("f1")),
			);

			expect(markedSeen(host)).toEqual(["n1-answer"]);
		});

		it("is marked on a file's thread once it clears the file bar", async () => {
			await openLooking(host, answeredOnFile("f1"));
			await scrollIntoView(cardOf(aThreadId("f1")));

			await scrollDownTo(BELOW_FILE_BAR, answerOn(aThreadId("f1")));

			expect(markedSeen(host)).toEqual(["f1-answer"]);
		});
	});

	describe("a mark the store refuses", () => {
		beforeEach(async () => {
			host.refusesNext("mark_replies_seen", BUSY);
			await openLooking(host, answered("c1"));
			await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));
		});

		it("tells the user why", () => {
			expect(errorsShown()).toEqual([BUSY.message]);
		});

		it("is asked for again once the reply comes back into view", async () => {
			await scrollOutOfView(answerOn(aThreadId("c1")));

			await scrollIntoView(answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual(["c1-answer", "c1-answer"]);
		});
	});

	describe("marks the store keeps refusing", () => {
		beforeEach(async () => {
			host.refuses("mark_replies_seen", READ_ONLY);
			await openLooking(host, answered("c1"), answered("c2"), answered("c3"));
			await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));
			dismissToast(toasts.items[0].id);
		});

		it("are told to the user once, however often they are asked for", async () => {
			await scrollOutOfView(answerOn(aThreadId("c1")));

			await scrollIntoView(answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual(["c1-answer", "c1-answer"]);
			expect(errorsShown()).toEqual([]);
		});

		it("are told again when one is refused after another went through", async () => {
			host.seedResponse("mark_replies_seen", 1);
			await scrollIntoView(cardOf(aThreadId("c2")), answerOn(aThreadId("c2")));
			host.refuses("mark_replies_seen", READ_ONLY);

			await scrollIntoView(cardOf(aThreadId("c3")), answerOn(aThreadId("c3")));

			expect(errorsShown()).toEqual([READ_ONLY.message]);
		});
	});

	describe("an unseen reply in a settled thread's folded card", () => {
		beforeEach(async () => {
			await openLooking(host, seen(answered("c0")), done(answered("c1")));
			await scrollIntoView(cardOf(aThreadId("c1")));
		});

		it("stays unread while the card is folded", () => {
			expect(screen.queryByText("answer on c1")).toBeNull();
			expect(markedSeen(host)).toEqual([]);
		});

		it("is marked once the card is unfolded", async () => {
			await press("Expand thread");

			await scrollIntoView(answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual(["c1-answer"]);
		});
	});

	describe("an unseen reply that later entries fold away", () => {
		beforeEach(async () => {
			const thread = answered("c1");
			const later = [3_000, 3_001, 3_002, 3_003].map((created_at) =>
				aReply({ id: aReplyId(`later-${created_at}`), created_at }),
			);
			await openLooking(host, {
				...thread,
				replies: [...thread.replies, ...later],
			});
			await scrollIntoView(cardOf(aThreadId("c1")));
		});

		it("stays unread while it is folded away", () => {
			expect(screen.queryByText("answer on c1")).toBeNull();
			expect(markedSeen(host)).toEqual([]);
		});

		it("is marked once it is expanded", async () => {
			await press("Show 2 earlier replies");

			await scrollIntoView(answerOn(aThreadId("c1")));

			expect(markedSeen(host)).toEqual(["c1-answer"]);
		});
	});
});
