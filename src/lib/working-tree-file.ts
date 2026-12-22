import { safeInvoke } from "./invoke.js";
import type { DiffRequestOptions, FileDiff } from "./types.js";

export type StagingSection = "unstaged" | "staged" | "conflicted";

/** A file of the staging panel's lists, named with the list it was opened from. */
export interface StagingFile {
	readonly path: string;
	readonly kind: StagingSection;
}

/** Reads the diff of `file`, which the merge editor does for a conflicted one. */
export async function readStagingFileDiff(
	repository: string,
	{ path, kind }: StagingFile,
	options: DiffRequestOptions,
): Promise<FileDiff[]> {
	const files = await safeInvoke<FileDiff[]>(
		kind === "unstaged" ? "diff_unstaged" : "diff_staged",
		{ path: repository, filePath: path, options },
	);
	// A new rename can land under an already-open ordinary filename.
	if (files.some((file) => file.path_bytes || file.old_path_bytes))
		throw new Error(
			"Working-tree previews require UTF-8 filenames. Use the file list for whole-file changes.",
		);

	return files;
}

/** A tracked file opened whole as the working tree has it now, changed or not. */
export interface CurrentFile {
	readonly path: string;
}

export function readCurrentFile(
	repository: string,
	{ path }: CurrentFile,
): Promise<FileDiff[]> {
	return safeInvoke<FileDiff[]>("open_current_file", {
		path: repository,
		filePath: path,
	});
}
