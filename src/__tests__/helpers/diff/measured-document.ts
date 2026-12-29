import { render, screen } from "@testing-library/svelte";
import type { MarkdownRow } from "../../../lib/command-replies.js";
import { clockContext } from "../clock-context.js";
import { RENDERED_BLOCK, RENDERED_DIFF } from "../diff-parts.js";
import { stubLayout } from "../layout-stub.js";
import { aMarkup } from "../markup.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import DiffPanel from "./controlled-diff-panel.svelte";
import { clampScrollTop } from "./diff-lines.js";
import { navDiff } from "./diff-panel-files.js";
import { preferencesWith } from "./diff-preferences.js";
import { diffProps } from "./shown-diff.js";

export const changeLines = [3, 9, 17, 23];

export const measuredParagraph = (text: string, top: number, height: number) =>
	`<p data-test-top="${top}" data-test-height="${height}">${text}</p>`;

export const renderedContentHeight = 330;

export const twoSidedChange = (line: number, nextTop: number): MarkdownRow => ({
	kind: "changed",
	beforeHtml: aMarkup(measuredParagraph(`before ${line}`, line * 10, 10)),
	afterHtml: aMarkup(
		measuredParagraph(
			`after ${line}`,
			line * 10 + 10,
			nextTop - (line * 10 + 10),
		),
	),
	beforeSpan: [line, line],
	afterStart: line,
	afterEnd: line,
});

export function addedOrRemovedBlock(
	side: "added" | "removed",
	line: number,
	index: number,
) {
	const nextLine = changeLines[index + 1];
	const nextTop =
		nextLine === undefined ? renderedContentHeight : nextLine * 10;

	return measuredParagraph(`${side} ${line}`, line * 10, nextTop - line * 10);
}

interface MeasuredDocument {
	readonly layoutMode: "inline" | "split";
	readonly rows: readonly MarkdownRow[];
	readonly block: string;
	readonly contentHeight?: number;
	readonly viewportHeight?: number;
}

export async function openMeasured(
	host: RepositoryReadHost,
	{
		layoutMode,
		rows,
		block,
		contentHeight = renderedContentHeight,
		viewportHeight = 100,
	}: MeasuredDocument,
) {
	host.seedResponse("render_markdown_diff", {
		rows,
		whitespaceOnly: false,
		changedLines: changeLines,
	});
	const paneTop = 160;
	stubLayout({
		width: 900,
		height: 400,
		measure(element) {
			if (element.matches(RENDERED_DIFF)) {
				return { top: paneTop, height: viewportHeight };
			}

			if (!element.matches(RENDERED_BLOCK)) return;

			const block = element.querySelector<HTMLElement>("[data-test-top]");
			const viewport = element.closest<HTMLElement>(RENDERED_DIFF);
			if (!block || !viewport) return;

			return {
				top: paneTop + Number(block.dataset.testTop) - viewport.scrollTop,
				height: Number(block.dataset.testHeight),
			};
		},
	});
	render(DiffPanel, {
		props: diffProps({
			diffPreferences: preferencesWith({
				layoutMode,
				renderMode: "rendered",
			}),
			file: { ...navDiff, path: "README.md" },
			kind: "unstaged",
			repoPath: "/repo",
		}),
		context: clockContext(),
	});
	const text = await screen.findByText(block);
	const viewport = text.closest<HTMLElement>(RENDERED_DIFF);
	if (!viewport) throw new Error("rendered diff viewport missing");

	clampScrollTop(viewport, contentHeight);

	return viewport;
}

export function openMeasuredWithClampedTail(host: RepositoryReadHost) {
	const blockHeight = 40;
	const rows = Array.from(
		{ length: 6 },
		(_, index): MarkdownRow => ({
			kind: "added",
			html: aMarkup(
				measuredParagraph(
					`block ${index + 1}`,
					index * blockHeight,
					blockHeight,
				),
			),
			afterStart: index * 2 + 1,
			afterEnd: index * 2 + 1,
		}),
	);

	return openMeasured(host, {
		layoutMode: "inline",
		rows,
		block: "block 1",
		contentHeight: rows.length * blockHeight,
		viewportHeight: 110,
	});
}
