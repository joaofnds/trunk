import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import FileFinder from "../../../components/files/FileFinder.svelte";
import type {
	FileLabelStyle,
	TrackedFile,
} from "../../../lib/command-replies.js";
import { FILE_LABEL_STYLE } from "../../../lib/files/file-label-style.svelte.js";
import { displayPath } from "../../../lib/files/file-status.js";

const THREE_FILES: TrackedFile[] = [
	{ path: "src/alpha.ts", changed: false },
	{ path: "src/beta.ts", changed: true },
	{ path: "src/gamma.ts", changed: false },
];

export function showFileFinder(
	props: Partial<ComponentProps<typeof FileFinder>> = {},
	labels: FileLabelStyle = "filename-first",
): readonly string[] {
	const asked: string[] = [];
	render(FileFinder, {
		context: new Map([[FILE_LABEL_STYLE, { current: labels }]]),
		props: {
			files: THREE_FILES,
			purpose: "comment",
			commentTallies: new Map(),
			onselect: (path) => asked.push(`open ${displayPath(path)}`),
			onclose: () => asked.push("close"),
			...props,
		},
	});

	return asked;
}

export function finderField(): HTMLElement {
	return screen.getByRole("combobox");
}

export function finderList(): HTMLElement {
	return screen.getByRole("listbox");
}

export function selectedResult(): HTMLElement {
	return screen.getByRole("option", { selected: true });
}

export function resultLabels(): string[] {
	return screen
		.getAllByRole("option")
		.map((result) => result.textContent?.trim() ?? "");
}

export async function pressInFinder(...keys: readonly string[]): Promise<void> {
	for (const key of keys) await fireEvent.keyDown(finderField(), { key });
}

export async function findFile(text: string): Promise<void> {
	await fireEvent.input(finderField(), { target: { value: text } });
}
