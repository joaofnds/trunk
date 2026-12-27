import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { LOOKING } from "../../__tests__/helpers/review/marked-seen.js";
import {
	answerOn,
	cardOf,
	scrollIntoView,
	scrollOutOfView,
} from "../../__tests__/helpers/review/replies-in-view.js";
import {
	answered,
	anUnseenAnswer,
	seen,
} from "../../__tests__/helpers/review/unread-answers.js";
import {
	readWhileInView,
	stateTallyText,
	unreadCount,
	unreadMark,
} from "../../__tests__/helpers/review/unread-marks.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	ReviewPanelHost,
	SETTLED,
} from "../../__tests__/helpers/review-panel-host.js";
import ReviewPanel from "./ReviewPanel.svelte";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

describe(ReviewPanel, () => {
	describe("a thread with an agent's reply nobody has seen", () => {
		beforeEach(() => host.holdsOnMain(answered("c1")));

		it("is counted in the header", async () => {
			await host.open();

			expect(unreadCount()).toBe("1 unread thread");
		});

		it("is marked unread on its card", async () => {
			await host.open();

			expect(unreadMark()).toBeInTheDocument();
		});

		it("is counted while the filter hides it", async () => {
			await host.open({ threadFilter: SETTLED });

			expect(unreadCount()).toBe("1 unread thread");
		});

		it("is tallied by state as a seen one is", async () => {
			const unseen = await host.open();
			const unseenTallies = stateTallyText();
			unseen.unmount();
			host.holdsOnMain(seen(answered("c1")));

			await host.open();

			expect(stateTallyText()).toBe(unseenTallies);
		});
	});

	describe("a thread whose earlier agent reply is unseen and later one seen", () => {
		beforeEach(async () => {
			const later = {
				...anUnseenAnswer("later", "a later answer"),
				seen: true,
			};
			const thread = answered("c1");
			host.holdsOnMain({ ...thread, replies: [...thread.replies, later] });
			await host.open();
		});

		it("is counted in the header", () => {
			expect(unreadCount()).toBe("1 unread thread");
		});

		it("is marked unread on its card", () => {
			expect(unreadMark()).toBeInTheDocument();
		});
	});

	describe("a thread whose agent reply was seen", () => {
		beforeEach(async () => {
			host.holdsOnMain(seen(answered("c1")));
			await host.open();
		});

		it("is not counted in the header", () => {
			expect(unreadCount()).toBeNull();
		});

		it("is not marked on its card", () => {
			expect(unreadMark()).toBeNull();
		});
	});

	describe("a reply the user reads in the panel", () => {
		it("keeps its marker while its card stays in view", async () => {
			await readWhileInView(host);

			expect(unreadMark()).toBeInTheDocument();
		});

		it("leaves the header's count as soon as the store says it is seen", async () => {
			await readWhileInView(host);

			expect(unreadCount()).toBeNull();
		});

		it("has no marker the next time its card is shown", async () => {
			await readWhileInView(host);
			await scrollOutOfView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));

			await scrollIntoView(cardOf(aThreadId("c1")));

			expect(unreadMark()).toBeNull();
		});

		it.each([
			{ away: "the window loses focus", props: { windowFocused: false } },
			{ away: "another tab comes to the front", props: { keysActive: false } },
			{ away: "a diff covers the panel", props: { shown: false } },
		])(
			"has no marker once $away and its card is shown again",
			async ({ props }) => {
				const view = await readWhileInView(host);
				await view.rerender(host.propsWith({ ...LOOKING, ...props }));
				await repliesShown();

				await view.rerender(host.propsWith(LOOKING));
				await repliesShown();

				expect(unreadMark()).toBeNull();
			},
		);

		it("has no marker once its card folds", async () => {
			await readWhileInView(host);

			await press("Collapse thread");

			expect(unreadMark()).toBeNull();
		});
	});
});
