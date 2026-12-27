import { fireEvent, screen } from "@testing-library/svelte";
import type { FakeMenu } from "../../../tests/app/fakes/menu.js";
import { repliesShown } from "./replies-shown.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

const MORE = "More view options";
const IGNORE_WHITESPACE = "Ignore Whitespace Changes";

export async function openMoreOptions(
	host: RepositoryReadHost,
): Promise<FakeMenu> {
	await openMoreOf(screen.getByRole("button", { name: MORE }));

	return host.contextMenu;
}

export async function ignoreWhitespaceInTheSecondDiff(
	host: RepositoryReadHost,
): Promise<void> {
	await openMoreOf(moreButtons()[1]);
	await host.choose(IGNORE_WHITESPACE);
}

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
	return screen.getAllByRole("button", { name: MORE });
}

async function openMoreOf(button: HTMLElement): Promise<void> {
	await fireEvent.click(button);
	await repliesShown();
}
