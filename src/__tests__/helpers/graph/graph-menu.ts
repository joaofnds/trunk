import { screen, waitFor } from "@testing-library/svelte";
import { expect } from "vitest";
import type { GraphCommit } from "../../../lib/command-replies.js";
import { openGraph } from "../open-graph.js";
import type { GraphHost } from "./graph-host.js";

export async function questionBeforeReset(
	host: GraphHost,
	mode: "Soft" | "Mixed" | "Hard",
	commits: readonly GraphCommit[],
	headBranch: string | null = null,
): Promise<string> {
	host.seedCommits(commits);
	openGraph({ headBranch });
	await host.openMenuOnRow(1);
	host.contextMenu.choose(mode);
	await waitFor(() => expect(host.dialog.questions).toHaveLength(1));

	return host.dialog.questions[0];
}

export function columnsOffered(host: GraphHost): string[] {
	return host.menuLabels.filter(
		(label) => host.contextMenu.checked(label) !== undefined,
	);
}

export function headerBar(): Element {
	const bar = screen.getByTestId("column-header").parentElement;
	if (!bar) throw new Error("the column header has no bar around it");

	return bar;
}
