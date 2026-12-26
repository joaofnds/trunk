import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import FileRow from "../../../components/files/FileRow.svelte";
import type { FileLabelStyle } from "../../../lib/command-replies.js";
import { FILE_LABEL_STYLE } from "../../../lib/files/file-label-style.svelte.js";
import type { FilteredFile } from "../../../lib/files/path-filter.js";
import { getByTooltip } from "../by-tooltip.js";
import { makeFile } from "../factories.js";

export function showFileRow(
	props: Partial<ComponentProps<typeof FileRow>> = {},
	labels: FileLabelStyle = "filename-first",
): readonly string[] {
	const asked: string[] = [];
	render(FileRow, {
		context: new Map([[FILE_LABEL_STYLE, { current: labels }]]),
		props: {
			file: makeFile("README.md"),
			role: "option",
			staging: { action: "stage", run: () => asked.push("act") },
			onclick: () => asked.push("open"),
			oncontextmenu: () => asked.push("menu"),
			onfocus: () => {},
			isLoading: false,
			depth: 0,
			selected: false,
			commentTally: null,
			...props,
		},
	});

	return asked;
}

export function renamed(oldPath: string, path: string): FilteredFile {
	return { ...makeFile(path, "Renamed"), old_path: oldPath };
}

export function labelText(title: string): string {
	return (
		getByTooltip(document.body, title)
			.textContent?.trim()
			.replace(/\s+/g, " ") ?? ""
	);
}
