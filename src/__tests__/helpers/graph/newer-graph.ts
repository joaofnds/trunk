import { screen } from "@testing-library/svelte";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import { graphOf, PAGE } from "../graph-commits.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { mountGraphAt } from "./graph-at-revision.js";
import { jumpTo } from "./graph-jump.js";
import { commitAt, historyOf } from "./graph-pages.js";
import { numbersShownOn, statsOf } from "./graph-stats.js";

const SHOWN = historyOf(PAGE + 1);
const FETCHED = commitAt(PAGE, { tag: "fetched" });

/** Jumps to a commit that only the graph of revision 2 holds while revision 1 is
 *  still shown. The two share their first commit. */
export async function jumpToFetchedCommit(
	host: RepositoryReadHost,
	clock: FakeScheduler,
): Promise<string> {
	host.seedGraph(graphOf(SHOWN), statsOf(SHOWN));
	const view = mountGraphAt(clock, 1);
	await numbersShownOn(0);
	host.seedGraph(
		graphOf([SHOWN[0], FETCHED], { revision: 2 }),
		statsOf([FETCHED]),
	);

	await jumpTo(view.component, FETCHED.oid);
	await screen.findByText(FETCHED.summary);

	return FETCHED.oid;
}
