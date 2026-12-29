import { fireEvent, screen } from "@testing-library/svelte";
import { repliesShown } from "../replies-shown.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { LOGIN, OpenRebaseEditor } from "./rebase-editor.js";

export const DISK_FULL = { code: "io_error", message: "disk full" } as const;

export async function openPlan(
	host: RepositoryReadHost,
	repository: { readonly repoPath?: string } = {},
): Promise<OpenRebaseEditor> {
	const editor = new OpenRebaseEditor(host, repository);
	await repliesShown();

	return editor;
}

export function columnEdge(column: string): HTMLElement {
	return screen.getByRole("slider", { name: `Resize ${column} column` });
}

export function columnsShown(): readonly (string | null)[] {
	return screen
		.getAllByRole("slider")
		.map((edge) => edge.getAttribute("aria-label"));
}

export async function pressColumnEdge(
	column: string,
	key: string,
	times = 1,
): Promise<void> {
	for (let count = 0; count < times; count++) {
		await fireEvent.keyDown(columnEdge(column), { key });
	}
}

export async function dragColumnEdge(
	column: string,
	from: number,
	to: number,
): Promise<void> {
	await fireEvent.mouseDown(columnEdge(column), { clientX: from });
	await fireEvent.mouseMove(window, { clientX: to });
	await fireEvent.mouseUp(window);
}

export function columnSaves(
	host: RepositoryReadHost,
	key: string,
): readonly unknown[] {
	return host
		.sent("prefs_set")
		.filter((sent) => sent.key === key)
		.map(({ value }) => value);
}

export function cannotRead(host: RepositoryReadHost, unreadable: string): void {
	host.preferences.refuseReadsOf(unreadable, DISK_FULL);
}

export const nowInSeconds = Date.parse("2026-07-28T10:29:00Z") / 1000;

export function openAgedDays(
	host: RepositoryReadHost,
	days: number,
): OpenRebaseEditor {
	return new OpenRebaseEditor(host, {
		startedAt: nowInSeconds * 1000,
		commits: [
			{ ...LOGIN, author_timestamp: nowInSeconds - days * 24 * 60 * 60 },
		],
	});
}
