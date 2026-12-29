import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import CommentComposer from "../../../components/diff/CommentComposer.svelte";
import { ReviewComposerSession } from "../../../lib/review/review-composer.svelte.js";
import { clockContext } from "../clock-context.js";
import { shownAtOnce } from "../review/shown-at-once.js";
import { COMMITTED, linesTaken } from "./shown-composer.js";

export function composerProps(
	session = new ReviewComposerSession(shownAtOnce),
): ComponentProps<typeof CommentComposer> {
	return {
		target: COMMITTED,
		captured: linesTaken(1),
		repoPath: "/repo",
		composerSession: session,
		extendable: false,
		placement: "row",
		canSubmit: true,
		activeReview: null,
		onclose: () => session.close(),
	};
}

export function mountComposer(
	scheduler: FakeScheduler,
	props = composerProps(),
) {
	return render(CommentComposer, {
		props: props,
		context: clockContext(scheduler),
	});
}
