import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import type { FileKey } from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";

export type StagingSection = "unstaged" | "staged" | "conflicted";

export type StagingAction = "stage" | "unstage" | "discard";
export type StagingSide = Exclude<StagingSection, "conflicted">;

/** What the diff that starts a staging action has to say of it later. */
export interface StagingActionCompletion {
	/** Whether the file the action was taken on is still the one on show. */
	isCurrent(): boolean;
	/** The action is done, and `emptiedBy` names it when it left nothing to show. */
	complete(emptiedBy?: StagingAction): Promise<void>;
}

/** A file of the staging panel's lists, named with the list it was opened from. */
export interface StagingFile {
	readonly path: FileKey;
	readonly kind: StagingSection;
}

/** Reads the diff of `file`, which the merge editor does for a conflicted one. */
export async function readStagingFileDiff(
	repository: string,
	{ path, kind }: StagingFile,
	options: DiffRequestOptions,
): Promise<FileDiff[]> {
	const files = await safeInvoke(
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
	readonly path: FileKey;
}

export function readCurrentFile(
	repository: string,
	{ path }: CurrentFile,
): Promise<FileDiff[]> {
	return safeInvoke("open_current_file", {
		path: repository,
		filePath: path,
	});
}

/**
 * Whether a change confined to `changed` can alter what the views of the `open`
 * files show. A staged diff reads the index rather than the working tree, and an
 * operation that rewrites HEAD moves what every diff compares against, so any
 * write under `.git` counts alongside a write to an open file itself. An empty
 * `changed` is a change whose extent the writer could not state, so it concerns
 * everything.
 */
export function altersOpenFiles(
	changed: readonly string[],
	open: readonly string[],
): boolean {
	if (changed.length === 0) return true;

	return changed.some(
		(path) =>
			open.includes(path) || path === ".git" || path.startsWith(".git/"),
	);
}
