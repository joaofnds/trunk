import { render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import FileRow from "../../components/files/FileRow.svelte";
import type { FileLabelStyle } from "../../lib/command-replies.js";
import { FILE_LABEL_STYLE } from "../../lib/files/file-label-style.svelte.js";
import type { FilteredFile } from "../../lib/files/path-filter.js";
import { makeFile } from "./factories.js";

/** The row of an unstaged `README.md` in a flat list, and what it asked for. */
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

/** A file renamed from `oldPath` to `path`. */
export function renamed(oldPath: string, path: string): FilteredFile {
	return { ...makeFile(path, "Renamed"), old_path: oldPath };
}

/** What the row's path label reads. */
export function labelText(title: string): string {
	return (
		screen.getByTitle(title).textContent?.trim().replace(/\s+/g, " ") ?? ""
	);
}
