import type { ComponentProps } from "svelte";
import type DiffToolbar from "../../../components/diff/DiffToolbar.svelte";
import type { FileDiff } from "../../../lib/command-replies.js";
import { changedFile } from "../changed-file.js";

type ShownFileHeader = ComponentProps<typeof DiffToolbar>["shown"];

export function shownFile(
	path: string,
	overrides: Partial<FileDiff> = {},
): ShownFileHeader {
	const file = { ...changedFile([], path), ...overrides };

	return {
		kind: "commit",
		path,
		file,
		named: file,
		status: file.status,
		byteEscaped: false,
	};
}

export const NOTHING_SHOWN: ShownFileHeader = {
	kind: "commit",
	path: null,
	file: null,
	named: null,
	status: null,
	byteEscaped: false,
};
