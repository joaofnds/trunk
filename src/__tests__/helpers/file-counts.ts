import { screen, within } from "@testing-library/svelte";

export function countsShown(pane: HTMLElement = document.body) {
	const files = within(pane).getByText(/files? changed$/);
	const bar = files.closest<HTMLElement>("div");
	if (!bar) throw new Error("the count of files is in no bar");

	return { files: files.textContent, ...linesShownIn(bar) };
}

export function linesShownIn(element: HTMLElement) {
	return {
		added: within(element).queryByText(/^\+\d/)?.textContent,
		removed: within(element).queryByText(/^−\d/)?.textContent,
	};
}

export function addedLineTotal(): string | undefined {
	return countsShown(screen.getByTestId("commit-detail")).added;
}
