import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { expect } from "vitest";
import type {
	GraphResponse,
	RefsResponse,
} from "../../../lib/command-replies.js";
import { makeBranch } from "../factories.js";
import { graphOf } from "../graph-commits.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

export function refsOn(name: string): RefsResponse {
	return {
		local: [makeBranch(name, { is_head: true })],
		remote: [],
		tags: [],
		stashes: [],
	};
}

export function graphAtRevision(revision: number): GraphResponse {
	return graphOf([], { revision });
}

export const FIELD = "Stash name";

export async function nameTheStash(name: string): Promise<HTMLElement> {
	await fireEvent.click(
		await screen.findByRole("button", { name: "Create new stash" }),
	);
	const field = screen.getByRole("textbox", { name: FIELD });
	await fireEvent.input(field, { target: { value: name } });
	return field;
}

export async function openMenu(host: RepositoryReadHost, row: HTMLElement) {
	await fireEvent.contextMenu(row);
	await waitFor(() =>
		expect(host.contextMenu.items().length).toBeGreaterThan(0),
	);
}

export async function remoteTopic() {
	await fireEvent.click(await screen.findByText("Remote (1)"));
	return within(screen.getByTestId("branch-section-remote")).getByRole(
		"button",
		{ name: "topic" },
	);
}
