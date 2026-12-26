import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { expect } from "vitest";
import { ROW_HEIGHT } from "../../../lib/chrome-heights.js";
import type { GraphCommit } from "../../../lib/command-replies.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { listViewport } from "./graph-panning.js";

export function statsOf(commits: readonly GraphCommit[]) {
	return Object.fromEntries(
		commits.map(({ oid }) => [
			oid,
			{ files_changed: 1, insertions: 11, deletions: 0 },
		]),
	);
}

export function additionsOn(row: number): Element | null | undefined {
	return screen
		.getByText(`commit ${row}`)
		.closest("[data-testid=commit-row]")
		?.querySelector('[data-diff-seg="add"]');
}

export async function numbersShownOn(row: number): Promise<void> {
	await waitFor(() => expect(additionsOn(row)).toBeTruthy());
}

export function mountedEnd(container: HTMLElement): number {
	const rows = container.querySelectorAll<HTMLElement>("[data-original-index]");

	return (
		Math.max(
			...Array.from(rows).map((row) => Number(row.dataset.originalIndex)),
		) + 1
	);
}

export function rowsAsked(host: RepositoryReadHost): number[][] {
	return host
		.sent("get_commit_stats")
		.map(({ offset, count }) =>
			Array.from({ length: Number(count) }, (_, i) => Number(offset) + i),
		);
}

export async function scrollToRow(
	container: HTMLElement,
	row: number,
): Promise<void> {
	await fireEvent.scroll(listViewport(container), {
		target: { scrollTop: row * ROW_HEIGHT },
	});
}
