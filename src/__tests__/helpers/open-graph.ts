import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import CommitGraph from "../../components/graph/CommitGraph.svelte";
import {
	realScheduler,
	SCHEDULER,
	type Scheduler,
} from "../../lib/scheduler.js";
import { graphOf } from "./graph-props.js";
import { reactiveProps } from "./reactive-props.svelte.js";

/** The commit graph of `/test/repo` in the tab on screen, with nothing reviewed. A
 *  change to the `props` it returns reaches the graph as a parent's would. */
export function openGraph(
	given: Partial<ComponentProps<typeof CommitGraph>> = {},
	{ scheduler = realScheduler }: { scheduler?: Scheduler } = {},
) {
	const props = reactiveProps<ComponentProps<typeof CommitGraph>>({
		...graphOf("/test/repo"),
		...given,
	});
	const rendered = render(CommitGraph, {
		props,
		context: new Map([[SCHEDULER, scheduler]]),
	});

	return { ...rendered, props };
}
