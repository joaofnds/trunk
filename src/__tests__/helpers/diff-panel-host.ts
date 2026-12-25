import { fireEvent, waitFor, within } from "@testing-library/svelte";
import { expect, onTestFinished } from "vitest";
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

export function diffPanelHost(): RepositoryReadHost {
	stubLayout({ width: 900, height: 400 });
	onTestFinished(restoreLayout);
	const host = RepositoryReadHost.untilTestEnds();
	for (const action of LINE_ACTIONS) {
		host.seedResponse(action, { file_still_changed: true });
	}
	host.accepts("add_thread", "get_draft", "save_draft", "delete_draft");

	return host;
}

export async function openMore(
	host: RepositoryReadHost,
	scope: HTMLElement = document.body,
) {
	host.contextMenu.dismiss();
	await fireEvent.click(
		within(scope).getByRole("button", { name: "More view options" }),
	);
}

export async function menuOffers(host: RepositoryReadHost, text: string) {
	await waitFor(() => expect(host.contextMenu.offers(text)).toBe(true));
}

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
