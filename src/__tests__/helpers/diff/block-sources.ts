import { fireEvent, screen } from "@testing-library/svelte";
import type { MarkdownDiff } from "../../../lib/command-replies.js";
import type { BlockSource } from "../../../lib/diff/markdown.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { showRendered } from "./rendered-diff.js";

export async function sourcesOf(
	document: MarkdownDiff,
	host: RepositoryReadHost,
	text: string | RegExp,
	layoutMode: "inline" | "split",
) {
	const asked: BlockSource[] = [];
	await showRendered(host, document, {
		layoutMode,
		onblockcontextmenu: (_event, source) => asked.push(source),
	});

	for (const copy of screen.getAllByText(text)) {
		await fireEvent.contextMenu(copy);
	}

	return asked;
}
