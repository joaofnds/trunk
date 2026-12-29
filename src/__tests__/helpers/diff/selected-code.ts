import { copiedCode } from "../../../lib/diff/code-copy.js";
import { codeText } from "../../../lib/diff/code-surface.js";
import { SelectedCode } from "../../../lib/diff/selected-code.js";
import { pressText } from "../press-text.js";

interface CodeSurfaceFixture {
	readonly markup: string;
	/** Each row's text by side, "" for a one-column surface. */
	readonly rows: readonly Readonly<Record<string, string>>[];
}

interface MarkedSelection {
	readonly start: number;
	readonly end: number;
	readonly backward?: boolean;
}

type CodeSelectionFixture = CodeSurfaceFixture & MarkedSelection;

function mountCode({ markup, rows }: CodeSurfaceFixture): HTMLElement {
	document.body.innerHTML = `<div data-code-selection>${markup}</div>`;
	const surface = document.querySelector<HTMLElement>("[data-code-selection]");
	if (!surface) throw new Error("Missing code surface fixture");

	codeText((side) => rows.map((row) => row[side]))(surface);

	return surface;
}

function selectMarked({
	start,
	end,
	backward = false,
}: MarkedSelection): Selection {
	const anchor = document.querySelector("[data-start]")?.firstChild;
	const focus = document.querySelector("[data-end]")?.firstChild;
	const selection = document.getSelection();
	if (!anchor || !focus || !selection) {
		throw new Error("Missing selection fixture");
	}

	pressText(backward ? focus : anchor);
	if (backward) selection.setBaseAndExtent(focus, end, anchor, start);
	else selection.setBaseAndExtent(anchor, start, focus, end);

	return selection;
}

function selectCode(fixture: CodeSelectionFixture): {
	surface: HTMLElement;
	selection: Selection;
} {
	const surface = mountCode(fixture);
	return { surface, selection: selectMarked(fixture) };
}

export function copyCode(fixture: CodeSelectionFixture) {
	return copiedCode(selectCode(fixture).selection);
}

export function selectedCode(fixture: CodeSelectionFixture) {
	return SelectedCode.in(selectCode(fixture).selection);
}
