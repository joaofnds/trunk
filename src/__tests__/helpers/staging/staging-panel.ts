import { fireEvent, screen, within } from "@testing-library/svelte";
import { isEnabled } from "../../../drive-gestures.js";
import type { StagingSection } from "../../../lib/staging/working-tree-file.js";
import { getByTooltip } from "../by-tooltip.js";
import { press } from "../press-button.js";
import { repliesShown } from "../replies-shown.js";

export function sectionOf(section: StagingSection): HTMLElement {
	return screen.getByTestId(`staging-${section}-section`);
}

export function filesIn(section: StagingSection): (string | undefined)[] {
	return pathsOf(within(sectionOf(section)).queryAllByTestId("staging-file"));
}

export function filesListed(): (string | undefined)[] {
	return pathsOf(screen.queryAllByTestId("staging-file"));
}

function pathsOf(rows: readonly HTMLElement[]): (string | undefined)[] {
	return rows.map((row) => row.dataset.path);
}

export function rowOf(element: Element): HTMLElement {
	const row = element.closest<HTMLElement>('[data-testid="staging-file"]');
	if (!row) throw new Error("expected content inside a staging file row");

	return row;
}

export function fileRow(path: string): HTMLElement {
	return rowOf(getByTooltip(document.body, path));
}

export function folderRow(label: string): HTMLElement {
	return screen.getByRole("treeitem", {
		name: (name) => name.startsWith(label),
	});
}

/** The button `name` on `row`, or null while the row is busy and draws none. */
export function actionOn(row: HTMLElement, name: string): HTMLElement | null {
	if (!row.parentElement) throw new Error("expected a row on screen");

	return within(row.parentElement).queryByRole("button", { name });
}

export async function pressOn(row: HTMLElement, name: string): Promise<void> {
	const button = actionOn(row, name);
	if (!button) throw new Error(`the row offers no ${name}`);

	await fireEvent.click(button);
	await repliesShown();
}

export async function filterFiles(text: string): Promise<void> {
	await press("Filter files");
	await fireEvent.input(screen.getByRole("textbox", { name: "Filter files" }), {
		target: { value: text },
	});
}

export function buttonStates(...names: readonly string[]) {
	return names.map((name) => {
		const button = screen.getByRole("button", { name });
		const busy = button.getAttribute("aria-busy") === "true";

		return { name, busy, disabled: !busy && !isEnabled(button) };
	});
}
