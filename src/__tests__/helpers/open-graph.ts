import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import CommitGraph from "../../components/graph/CommitGraph.svelte";
import { createRemoteState } from "../../lib/remote/remote-state.svelte.js";
import {
	realScheduler,
	SCHEDULER,
	type Scheduler,
} from "../../lib/scheduler.js";
import { noReviewCounts } from "./review-props.js";

/** The commit graph of `/test/repo` in the tab on screen, with nothing reviewed. */
export function openGraph(
	props: Partial<ComponentProps<typeof CommitGraph>> = {},
	{ scheduler = realScheduler }: { scheduler?: Scheduler } = {},
) {
	return render(CommitGraph, {
		props: {
			...noReviewCounts(),
			repoPath: "/test/repo",
			remoteState: createRemoteState(),
			tabActive: true,
			...props,
		},
		context: new Map([[SCHEDULER, scheduler]]),
	});
}
