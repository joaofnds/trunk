import { fireEvent, screen } from "@testing-library/svelte";
import { repliesShown } from "./replies-shown.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

const IGNORE_WHITESPACE = "Ignore whitespace changes";

export async function ignoreWhitespaceInTheSecondDiff(
	host: RepositoryReadHost,
): Promise<void> {
	await openMoreOf(moreButtons()[1]);
	await host.choose(IGNORE_WHITESPACE);
}

/** Whether the More menu of each open diff shows whitespace changes ignored. */
export async function whitespaceIgnoredInEachDiff(
	host: RepositoryReadHost,
): Promise<(boolean | undefined)[]> {
	const ignored: (boolean | undefined)[] = [];
	for (const more of moreButtons()) {
		await openMoreOf(more);
		ignored.push(host.contextMenu.checked(IGNORE_WHITESPACE));
		host.contextMenu.dismiss();
	}

	return ignored;
}

function moreButtons(): HTMLElement[] {
	return screen.getAllByRole("button", { name: "More view options" });
}

async function openMoreOf(button: HTMLElement): Promise<void> {
	await fireEvent.click(button);
	await repliesShown();
}
