import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { expect } from "vitest";
import type { GraphCommit } from "../../../lib/command-replies.js";
import type { CommandName } from "../../../lib/invoke.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import type { GraphHost } from "./graph-host.js";

const FEATURE_ROW = 1;

export async function doubleClickPill(label: string): Promise<void> {
	await fireEvent.dblClick(await screen.findByRole("button", { name: label }));
	await repliesShown();
}

export async function checkOutFeatureCommit(host: GraphHost): Promise<void> {
	await host.openMenuOnRow(FEATURE_ROW);
	host.contextMenu.choose("Checkout Commit...");
	await waitFor(() => expect(host.dialog.questions).toHaveLength(1));
	await repliesShown();
}

export async function createBranchAtFeature(
	host: GraphHost,
	name: string,
): Promise<void> {
	await host.openMenuOnRow(FEATURE_ROW);
	host.contextMenu.choose("Create Branch...");
	await repliesShown();
	await fireEvent.input(screen.getByLabelText(/Branch name/), {
		target: { value: name },
	});
	await fireEvent.click(screen.getByRole("button", { name: "Create branch" }));
	await repliesShown();
}

export async function openRefusing(
	host: GraphHost,
	command: CommandName,
	commit: GraphCommit,
): Promise<void> {
	host.seedCommits([commit]);
	host.refuses(command, { code: "git_error", message: "it failed" });
	openGraph();
	await screen.findAllByTestId("commit-row");
	await repliesShown();
}

export async function chooseOnPill(
	host: GraphHost,
	label: string,
	item: string,
): Promise<void> {
	await host.openMenuOnPill(label);
	host.contextMenu.choose(item);
	await repliesShown();
}
