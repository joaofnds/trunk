import type { ComponentProps } from "svelte";
import type DiffToolbar from "../../components/diff/DiffToolbar.svelte";
import type { FileDiff } from "../../lib/command-replies.js";
import { changedFile } from "./diff-row-fixture.js";

type ShownFileHeader = ComponentProps<typeof DiffToolbar>["shown"];

/** What a toolbar reads of a diff open at the file at `path`. */
export function shownFile(
	path: string,
	overrides: Partial<FileDiff> = {},
): ShownFileHeader {
	const file = { ...changedFile([], path), ...overrides };
	return { path, file, status: file.status, byteEscaped: false };
}

/** What a toolbar reads of a diff that shows several files. */
export const NOTHING_SHOWN: ShownFileHeader = {
	path: null,
	file: undefined,
	status: null,
	byteEscaped: false,
};
