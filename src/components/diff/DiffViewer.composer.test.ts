import { screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import {
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { COMPOSER_FOOTER } from "../../__tests__/helpers/composer-parts.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { showDiffViewer } from "../../__tests__/helpers/diff/diff-viewer.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type {
	ComposerPlacement,
	DiffComposer,
} from "../../lib/review/composer-place.js";
import DiffViewer from "./DiffViewer.svelte";

const card = createRawSnippet<[ComposerPlacement]>((placement) => ({
	render: () => `<p>the composer card in the ${placement()}</p>`,
}));

function composerAt(line: number): DiffComposer {
	return {
		place: {
			path: "README.md",
			side: "New",
			startLine: line,
			endLine: line,
			wholeFile: false,
		},
		card,
	};
}

const oneLine = changedFile(
	[hunkWith("@@ -1 +1 @@", [unchanged("only line", 1)])],
	"README.md",
);

describe(DiffViewer, () => {
	describe("the comment composer", () => {
		it.each([
			{ layoutMode: "inline", contentMode: "hunk", view: '[data-pane="hunk"]' },
			{ layoutMode: "inline", contentMode: "full", view: '[data-pane="full"]' },
			{ layoutMode: "split", contentMode: "hunk", view: '[data-pane="split"]' },
		] as const)(
			"opens under its line inside $view",
			async ({ layoutMode, contentMode, view }) => {
				const { container } = await showDiffViewer({
					file: oneLine,
					composer: composerAt(1),
					preferences: preferencesWith({ layoutMode }),
					contentMode,
				});

				const card = screen.getByText(/^the composer card/);

				expect(card).toHaveTextContent("the composer card in the row");
				expect(container.querySelector(view)).toContainElement(card);
			},
		);

		it("opens below the diff when no line in view holds it", async () => {
			const { container } = await showDiffViewer({
				file: oneLine,
				composer: composerAt(40),
			});

			const card = screen.getByText(/^the composer card/);

			expect(card).toHaveTextContent("the composer card in the footer");
			expect(
				container.querySelector('[data-pane="hunk"]'),
			).not.toContainElement(card);
		});

		it("opens below rendered Markdown when no block holds its line", async () => {
			RepositoryReadHost.untilTestEnds().seedResponse("render_markdown_diff", {
				rows: [
					{
						kind: "added",
						html: aMarkup("<p>New block</p>"),
						afterStart: 1,
						afterEnd: 1,
					},
				],
				whitespaceOnly: false,
				changedLines: [1],
			});

			const { container } = await showDiffViewer({
				renderMode: "rendered",
				file: changedFile([], "README.md"),
				composer: composerAt(40),
			});

			expect(screen.getByText("New block")).toBeInTheDocument();
			expect(container.querySelector(COMPOSER_FOOTER)).toContainElement(
				screen.getByText("the composer card in the footer"),
			);
		});
	});
});
