import { render } from "@testing-library/svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { FakeIntersectionObserver } from "../../__tests__/helpers/fake-intersection-observer.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { answerOn } from "../../__tests__/helpers/review/replies-in-view.js";
import ReviewVisibilityHost from "../../__tests__/helpers/review/review-visibility-host.svelte";
import { panelThreadProps } from "../../__tests__/helpers/review/thread-card.js";
import { answered } from "../../__tests__/helpers/review/unread-answers.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { ReviewVisibility } from "../../lib/review/review-visibility.svelte.js";
import ThreadCard from "./ThreadCard.svelte";

describe(ThreadCard, () => {
	it("has its unseen replies watched where the panel watches", async () => {
		const visibility = new ReviewVisibility();
		onTestFinished(visibility.connect(document.body, () => 0));

		render(ReviewVisibilityHost, {
			props: { visibility, card: panelThreadProps(answered("c1")) },
			context: clockContext(),
		});
		await repliesShown();

		expect(FakeIntersectionObserver.observes(answerOn(aThreadId("c1")))).toBe(
			true,
		);
	});
});
