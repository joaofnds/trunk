import { fireEvent, waitFor, within } from "@testing-library/svelte";
import { expect, onTestFinished } from "vitest";
import { _resetToasts } from "../../lib/toast.svelte.js";
import { restoreLayout, stubLayout } from "./layout-stub.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { flushPrefs } from "./shown-diff.js";

const LINE_ACTIONS = [
	"stage_hunk",
	"unstage_hunk",
	"discard_hunk",
	"stage_lines",
	"unstage_lines",
	"discard_lines",
] as const;

/** The machine a diff panel runs on until the test ends. It takes every staging
 *  action and every comment, on a screen wide enough for the longest fixture
 *  line and tall enough to mount both hunks of a two-hunk file. */
export function diffPanelHost(): RepositoryReadHost {
	stubLayout({ width: 900, height: 400 });
	onTestFinished(restoreLayout);
	_resetToasts();
	const host = RepositoryReadHost.untilTestEnds();
	for (const action of LINE_ACTIONS)
		host.seedResponse(action, { file_still_changed: true });
	host.accepts("get_draft", "save_draft", "delete_draft");
	host.seedResponse("add_thread", "added");

	return host;
}

/** Opens the More menu of the diff inside `scope`. */
export async function openMore(
	host: RepositoryReadHost,
	scope: HTMLElement = document.body,
) {
	host.contextMenu.dismiss();
	await fireEvent.click(
		within(scope).getByRole("button", { name: "More view options" }),
	);
}

/** Settles once the menu on screen offers `text`. */
export async function menuOffers(host: RepositoryReadHost, text: string) {
	await waitFor(() => expect(host.contextMenu.offers(text)).toBe(true));
}

/** Chooses `text` from the More menu of the diff inside `scope`. */
export async function chooseFromMore(
	host: RepositoryReadHost,
	text: string,
	scope?: HTMLElement,
) {
	await openMore(host, scope);
	await menuOffers(host, text);
	host.contextMenu.choose(text);
	await flushPrefs();
}
