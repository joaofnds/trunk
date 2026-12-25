import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import type { Scheduler } from "../../lib/scheduler.js";
import { clockContext } from "./clock-context.js";
import { FakeRepositoryChanges } from "./fake-repository-changes.svelte.js";
import GraphOnPages from "./graph-on-pages.svelte";
import { graphProps } from "./graph-props.js";
import { reactiveProps } from "./reactive-props.svelte.js";

interface OpenGraphOptions {
	readonly scheduler?: Scheduler;
	readonly changes?: FakeRepositoryChanges;
}

/** The commit graph of `/test/repo` in the tab on screen, with nothing reviewed. A
 *  change to the `props` it returns reaches the graph as a parent's would, and what
 *  `changes` announces as the backend's. */
export function openGraph(
	given: Partial<Omit<ComponentProps<typeof GraphOnPages>, "changes">> = {},
	{ scheduler, changes = new FakeRepositoryChanges() }: OpenGraphOptions = {},
) {
	const props = reactiveProps<ComponentProps<typeof GraphOnPages>>({
		...graphProps("/test/repo"),
		...given,
		changes,
	});
	const rendered = render(GraphOnPages, {
		props,
		context: clockContext(scheduler),
	});

	return { ...rendered, props, changes, pages: rendered.component.pages };
}
