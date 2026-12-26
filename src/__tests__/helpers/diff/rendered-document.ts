import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { expect } from "vitest";
import type { MarkdownRow } from "../../../lib/command-replies.js";
import type { ShownLines } from "../../../lib/files/shown-file.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { diffHistory } from "./diff-history.js";
import { testDiff } from "./diff-panel-files.js";
import { preferencesWith } from "./diff-preferences.js";
import { showCommitDiff } from "./shown-diff.js";

export function answerRenderedRows(
	host: RepositoryReadHost,
	...rows: readonly MarkdownRow[]
) {
	host.seedResponse("render_markdown_diff", {
		rows,
		whitespaceOnly: false,
		changedLines: [],
	});
}

export async function showRenderedDocument(
	asked: ShownLines[],
	overrides: Record<string, unknown> = {},
) {
	await showCommitDiff({
		diffPreferences: preferencesWith({ renderMode: "rendered" }),
		file: { ...testDiff, path: "README.md" },
		history: diffHistory({ showLines: (shown) => asked.push(shown) }),
		...overrides,
	});
}

export async function openBlockMenuOn(host: RepositoryReadHost, text: string) {
	host.contextMenu.dismiss();
	await fireEvent.contextMenu(await screen.findByText(text));
}

export async function blockMenuShown(host: RepositoryReadHost) {
	await waitFor(() => expect(host.contextMenu.items()).not.toEqual([]));
}

export async function chooseFromBlockMenu(
	host: RepositoryReadHost,
	text: string,
) {
	await blockMenuShown(host);
	host.contextMenu.choose(text);
	await tick();
}
