import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import {
	createReviewThread,
	TWO_COMMITS,
} from "./histories/commented-change.js";

const ANSWER = "the guard was already there";

describe("an agent reply sent through the CLI", () => {
	afterEach(teardown);

	it("raises the header's unread count and leaves the thread open", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		const [thread] = app.threads.ids();

		await app.agent.reply(thread, ANSWER);
		await app.events.reviewStoreChanged();

		await app.elapseUntil("the header's unread count", () =>
			app.review.unreadSummary() === "1 unread thread" ? true : null,
		);
		expect(app.threads.states()).toEqual(["open"]);
	});

	it("is marked read once the panel shows it", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		const [thread] = app.threads.ids();
		await app.agent.reply(thread, ANSWER);
		await app.events.reviewStoreChanged();
		await app.elapseUntil("the header's unread count", () =>
			app.review.unreadSummary() === "1 unread thread" ? true : null,
		);

		await app.threads.bringReplyIntoView(ANSWER);

		await app.elapseUntil("the header's unread count to clear", () =>
			app.review.unreadSummary() === null ? true : null,
		);
	});
});
