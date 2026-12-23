import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import CommitGraph from "../../components/graph/CommitGraph.svelte";
import { createRemoteState } from "../../lib/remote/remote-state.svelte.js";
import {
	realScheduler,
	SCHEDULER,
	type Scheduler,
} from "../../lib/scheduler.js";
import { reactiveProps } from "./reactive-props.svelte.js";
import { noReviewCounts } from "./review-props.js";

/** The commit graph of `/test/repo` in the tab on screen, with nothing reviewed. A
 *  change to the `props` it returns reaches the graph as a parent's would. */
export function openGraph(
	given: Partial<ComponentProps<typeof CommitGraph>> = {},
	{ scheduler = realScheduler }: { scheduler?: Scheduler } = {},
) {
	const props = reactiveProps<ComponentProps<typeof CommitGraph>>({
		...noReviewCounts(),
		repoPath: "/test/repo",
		remoteState: createRemoteState(),
		tabActive: true,
		...given,
	});
	const rendered = render(CommitGraph, {
		props,
		context: new Map([[SCHEDULER, scheduler]]),
	});

	return { ...rendered, props };
}
