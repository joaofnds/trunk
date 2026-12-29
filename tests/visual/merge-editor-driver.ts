import type { Locator } from "playwright";
import { byTooltip } from "./by-tooltip.js";
import type { Scene } from "./scene.js";

export function mergeEditor(
	repository: string,
	file: string,
	size: { width: number; height: number },
): Scene<Locator> {
	return async (app, signal) => {
		await app.openRepository(repository, signal);
		await byTooltip(app.page.getByTestId("staging-file"), file).click({
			signal,
		});
		const editor = app.page.getByRole("region", {
			name: "Merge editor",
			exact: true,
		});
		await editor
			.getByRole("textbox", { name: "Merge output" })
			.waitFor({ signal });
		await app.resize(size.width, size.height);
		await app.idle(signal);

		return editor;
	};
}

/** The words in a conflict's header that are drawn over other words of it, on either
 *  side. */
export function wordsDrawnOverOthers(editor: Locator): Promise<string[]> {
	return editor.getByTestId("conflict-header").evaluateAll((headers) => {
		function wordsIn(header: Element) {
			const found: { words: string; box: DOMRect }[] = [];
			const texts = document.createTreeWalker(header, NodeFilter.SHOW_TEXT);
			while (texts.nextNode()) {
				const range = document.createRange();
				range.selectNodeContents(texts.currentNode);
				found.push({
					words: range.toString().trim(),
					box: range.getBoundingClientRect(),
				});
			}

			return found.filter(({ words }) => words !== "");
		}

		return headers.flatMap((header) => {
			const all = wordsIn(header);
			return all.flatMap(({ words, box }, index) =>
				all
					.slice(index + 1)
					.filter(
						(other) =>
							box.left < other.box.right &&
							other.box.left < box.right &&
							box.top < other.box.bottom &&
							other.box.top < box.bottom,
					)
					.map((other) => `${words} over ${other.words}`),
			);
		});
	});
}

export function measureMergeLayout(editor: Element) {
	function rect(selector: string) {
		const match = editor.querySelector(selector);
		if (!match) throw new Error(`Missing merge editor element: ${selector}`);

		return match.getBoundingClientRect();
	}

	function source(label: string) {
		const pane = `[aria-label="${label}"]`;
		const { top, bottom } = rect(`${pane} [data-conflict]`);

		return { pane: rect(pane), row: { top, bottom } };
	}

	const bounds = editor.getBoundingClientRect();
	const toolbar = rect('[aria-label="Merge file controls"]');
	const buttons = Array.from(
		editor.querySelectorAll('[aria-label="Merge file controls"] button'),
	);
	let previousRight = Math.max(toolbar.left, bounds.left, 0);
	const clippedOrOverlappingControls: Element[] = [];
	for (const button of buttons) {
		const box = button.getBoundingClientRect();
		const clipped =
			box.width <= 0 ||
			box.height <= 0 ||
			box.left < previousRight ||
			box.right > Math.min(toolbar.right, bounds.right, innerWidth) ||
			box.top < toolbar.top ||
			box.bottom > toolbar.bottom;
		if (clipped) clippedOrOverlappingControls.push(button);

		previousRight = box.right;
	}

	const current = source("Current (Ours)");
	const incoming = source("Incoming (Theirs)");
	const output = rect('textarea[aria-label="Merge output"]');

	return {
		controls: buttons.map((button) => button.getAttribute("aria-label")),
		clippedOrOverlappingControls: clippedOrOverlappingControls.map((button) =>
			button.getAttribute("aria-label"),
		),
		controlsBottom: toolbar.bottom,
		sourcesTop: Math.min(current.pane.top, incoming.pane.top),
		currentRow: current.row,
		incomingRow: incoming.row,
		sourcesBottom: Math.max(current.pane.bottom, incoming.pane.bottom),
		outputTop: output.top,
		visibleOutputHeight:
			Math.min(innerHeight, bounds.bottom, output.bottom) - output.top,
	};
}
