import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import CommitGraph from "../../components/graph/CommitGraph.svelte";
import type { Scheduler } from "../../lib/scheduler.js";
import { clockContext } from "./clock-context.js";
import { FakeRepositoryChanges } from "./fake-repository-changes.svelte.js";
import { graphOf } from "./graph-props.js";
import { reactiveProps } from "./reactive-props.svelte.js";

/** The commit graph of `/test/repo` in the tab on screen, with nothing reviewed. A
 *  change to the `props` it returns reaches the graph as a parent's would, and what
 *  `changes` announces as the backend's. */
export function openGraph(
	given: Partial<Omit<ComponentProps<typeof CommitGraph>, "changes">> = {},
	{ scheduler }: { scheduler?: Scheduler } = {},
) {
	const changes = new FakeRepositoryChanges();
	const props = reactiveProps<ComponentProps<typeof CommitGraph>>({
		...graphOf("/test/repo"),
		...given,
		changes,
	});
	const rendered = render(CommitGraph, {
		props,
		context: clockContext(scheduler),
	});

	return { ...rendered, props, changes };
}
