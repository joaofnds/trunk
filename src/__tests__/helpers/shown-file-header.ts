import type { ComponentProps } from "svelte";
import type DiffToolbar from "../../components/diff/DiffToolbar.svelte";
import type { FileDiff } from "../../lib/command-replies.js";
import { changedFileOf } from "../../lib/files/shown-file.js";
import { changedFile } from "./changed-file.js";

type ShownFileHeader = ComponentProps<typeof DiffToolbar>["shown"];

/** What a toolbar reads of a diff open at the file at `path`. */
export function shownFile(
	path: string,
	overrides: Partial<FileDiff> = {},
): ShownFileHeader {
	const file = { ...changedFile([], path), ...overrides };
	const named = changedFileOf(file);

	return { path, file, named, status: named.status, byteEscaped: false };
}

/** What a toolbar reads while no file is open. */
export const NOTHING_SHOWN: ShownFileHeader = {
	path: null,
	file: null,
	named: null,
	status: null,
	byteEscaped: false,
};
