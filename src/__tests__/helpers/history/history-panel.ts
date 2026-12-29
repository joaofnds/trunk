import { render, screen, within } from "@testing-library/svelte";
import FileHistoryPanel from "../../../components/history/FileHistoryPanel.svelte";
import type { LineSpan } from "../../../lib/command-replies.js";
import type { ShownFile } from "../../../lib/files/shown-file.js";
import type { FileHistoryVisit } from "../../../lib/history/file-history-visit.svelte.js";
import type { PressTarget } from "../../../lib/history/history-press.svelte.js";
import { clockContext } from "../clock-context.js";
import { aFileChange, type FakeFileHistories } from "./fake-file-histories.js";
import { pressTo } from "./press-to.js";
import { RETRY, RETRY_TEST, TIP, visitFrom } from "./retry-histories.js";

export function showHistory(
	visit: FileHistoryVisit,
	uncommittedLabel: string | null = null,
): readonly string[] {
	const inGraph: string[] = [];
	render(FileHistoryPanel, {
		props: {
			visit,
			uncommittedLabel,
			onshowcommit: (commit) => inGraph.push(commit),
		},
		context: clockContext(),
	});

	return inGraph;
}

const WROTE = aFileChange(TIP, {
	summary: "Retry with jitter",
	lines: { number: 13, text: "return retry(jitter(delay));", written: 1 },
});

const REMOVED = aFileChange("5eed000000000000000000000000000000000000", {
	summary: "Drop the second log line",
	lines: {
		number: 12,
		text: "const delay = backoff(attempt);",
		written: 0,
	},
});

export async function openLineHistory(
	histories: FakeFileHistories,
	lines: LineSpan,
	changes = [WROTE, REMOVED],
): Promise<void> {
	const scope = { ...RETRY, lines };
	histories.seed(scope, changes);

	const visit = visitFrom(histories, "diff");
	await visit.press(pressTo(histories, scope));
	showHistory(visit);
}

export function lineVersions(): HTMLElement[] {
	return within(
		screen.getByRole("listbox", {
			name: "Versions of lines 12–14 of src/retry.ts",
		}),
	).getAllByRole("option");
}

export async function pressHistory(
	histories: FakeFileHistories,
	target: PressTarget,
): Promise<FileHistoryVisit> {
	const visit = visitFrom(histories, "diff");
	showHistory(visit);
	await visit.press(target);

	return visit;
}

export const NEWEST = aFileChange(TIP, { summary: "Retry with jitter" });

export async function openHistory(
	histories: FakeFileHistories,
): Promise<FileHistoryVisit> {
	const visit = visitFrom(histories, "diff");
	await visit.press(pressTo(histories, RETRY));
	showHistory(visit);

	return visit;
}

export function versionList(): HTMLElement {
	return screen.getByRole("listbox", { name: "Versions of src/retry.ts" });
}

export async function openHistoryFrom(
	histories: FakeFileHistories,
	shown: ShownFile,
	uncommittedLabel?: string,
) {
	const visit = visitFrom(histories, "diff");
	await visit.press({ kind: "file", shown });
	showHistory(visit, uncommittedLabel);

	return visit;
}

export function markedVersions(): (string | null)[] {
	return within(versionList())
		.getAllByRole("option", { selected: true })
		.map((row) => row.textContent?.trim() ?? null);
}

export async function followTheTest(
	histories: FakeFileHistories,
): Promise<FileHistoryVisit> {
	const visit = visitFrom(histories, "diff");
	await visit.press(pressTo(histories, RETRY));
	await visit.show(NEWEST);
	await visit.showFile(RETRY_TEST.path);
	await visit.follow();
	showHistory(visit);

	return visit;
}
