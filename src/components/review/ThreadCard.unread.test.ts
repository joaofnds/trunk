import { render } from "@testing-library/svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { FakeIntersectionObserver } from "../../__tests__/helpers/fake-intersection-observer.js";
import { answerOn } from "../../__tests__/helpers/replies-in-view.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import ReviewVisibilityHost from "../../__tests__/helpers/review-visibility-host.svelte";
import { answered } from "../../__tests__/helpers/unread-answers.js";
import { ReviewVisibility } from "../../lib/review/review-visibility.svelte.js";
import ThreadCard from "./ThreadCard.svelte";

describe(ThreadCard, () => {
	it.each([
		{ variant: "panel" as const, watched: true },
		{ variant: "inline" as const, watched: false },
	])(
		"has an unseen reply watched: $watched, when it is drawn as $variant",
		async ({ variant, watched }) => {
			const visibility = new ReviewVisibility();
			onTestFinished(visibility.connect(document.body, () => 0));

			render(ReviewVisibilityHost, {
				props: { visibility, thread: answered("c1"), variant },
				context: clockContext(),
			});
			await repliesShown();

			expect(FakeIntersectionObserver.observes(answerOn(aThreadId("c1")))).toBe(
				watched,
			);
		},
	);
});
