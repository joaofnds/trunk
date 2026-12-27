import { screen } from "@testing-library/svelte";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import { makeRef } from "../factories.js";
import { FakeGraphSelection } from "../fake-graph-selection.svelte.js";
import { graphOf, PAGE } from "../graph-commits.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { mountGraphAt } from "./graph-at-revision.js";
import { jumpTo } from "./graph-jump.js";
import { historyOf, oidAt } from "./graph-pages.js";
import { numbersShownOn, scrollToRow, statsOf } from "./graph-stats.js";

const HISTORY = historyOf(2 * PAGE);

/** A graph with two pages loaded, scrolled to `row` of the second one, which is
 *  selected and shows its numbers. */
export async function readSecondPage(
	host: RepositoryReadHost,
	clock: FakeScheduler,
	row: number,
) {
	host.seedGraph(graphOf(HISTORY, { has_more: false }), statsOf(HISTORY));
	const view = mountGraphAt(clock, 1, {
		selection: FakeGraphSelection.of(oidAt(row)),
	});
	await screen.findByText("commit 0");
	await jumpTo(view.component, oidAt(row));
	await scrollToRow(view.container, row);
	await numbersShownOn(row);

	return {
		view,
		async fetchBranchOnto(fetched: number): Promise<void> {
			const commits = HISTORY.with(fetched, {
				...HISTORY[fetched],
				refs: [
					makeRef({ short_name: "origin/fetched", ref_type: "RemoteBranch" }),
				],
			});
			host.seedGraph(graphOf(commits, { revision: 2, has_more: false }));
			await view.changes.publish(2);
			await screen.findByText("origin/fetched");
		},
	};
}
