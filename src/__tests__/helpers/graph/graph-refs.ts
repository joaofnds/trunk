import { fireEvent, screen } from "@testing-library/svelte";
import type { RefLabel } from "../../../lib/command-replies.js";
import { findButton } from "../button-named.js";
import { MAIN_TIP } from "../graph-commits.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import type { GraphHost } from "./graph-host.js";

export async function openGraphOnRefs(
	host: GraphHost,
	...refs: readonly RefLabel[]
): Promise<void> {
	host.seedCommits([{ ...MAIN_TIP, refs }]);
	openGraph();
	await screen.findAllByTestId("commit-row");
	await repliesShown();
}

export async function hoverPill(label: string): Promise<void> {
	await fireEvent.mouseEnter(await findButton(label));
}

export function listedRefs(): (string | null)[] {
	return screen
		.getAllByRole("menuitem")
		.map((ref) => ref.getAttribute("aria-label"));
}
