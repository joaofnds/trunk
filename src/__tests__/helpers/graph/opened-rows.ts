import { fireEvent, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import type CommitGraph from "../../../components/graph/CommitGraph.svelte";
import { makeRef } from "../factories.js";
import { FakeGraphSelection } from "../fake-graph-selection.svelte.js";
import { TWO_COMMITS } from "../graph-commits.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import type { GraphHost } from "./graph-host.js";

export const FIRST = TWO_COMMITS[0];

export async function pressOnList(init: KeyboardEventInit, wipCount = 0) {
	const selection = new FakeGraphSelection();
	openGraph({ wipCount, selection });
	await screen.findByText("first commit");
	await fireEvent.keyDown(screen.getByRole("listbox"), init);

	return selection.asked;
}

export async function openUncommittedRow(
	props: Partial<ComponentProps<typeof CommitGraph>> = {},
) {
	openGraph({ wipCount: 1, ...props });
	await screen.findByText("first commit");

	return screen.getByText("// WIP").closest("[data-testid=commit-row]");
}

export async function openRowOnMain(
	host: GraphHost,
	props: Partial<ComponentProps<typeof CommitGraph>> = {},
) {
	host.seedCommits([{ ...FIRST, lane_ref: makeRef({ short_name: "main" }) }]);
	openGraph(props);
	await repliesShown();

	return screen.findByTestId("commit-row");
}
