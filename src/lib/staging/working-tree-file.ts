import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import type { FileKey } from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";

export type StagingSection = "unstaged" | "staged" | "conflicted";

export type IndexAction = "stage" | "unstage";
export type StagingAction = IndexAction | "discard";
export type StagingSide = Exclude<StagingSection, "conflicted">;

export interface StagingActionCompletion {
	isCurrent(): boolean;
	complete(emptiedBy?: StagingAction): Promise<void>;
}

export interface StagingFile {
	readonly path: FileKey;
	readonly kind: StagingSection;
}

export async function readStagingFileDiff(
	repository: string,
	{ path, kind }: StagingFile,
	options: DiffRequestOptions,
): Promise<FileDiff | null> {
	const files = await safeInvoke(
		kind === "unstaged" ? "diff_unstaged" : "diff_staged",
		{ path: repository, filePath: path, options },
	);
	const file = files.at(0) ?? null;
	// A new rename can land under an already-open ordinary filename.
	if (file?.path_bytes || file?.old_path_bytes) {
		throw new Error(
			"Working-tree previews require UTF-8 filenames. Use the file list for whole-file changes.",
		);
	}

	return file;
}

export interface CurrentFile {
	readonly path: FileKey;
}

export async function readCurrentFile(
	repository: string,
	{ path }: CurrentFile,
): Promise<FileDiff | null> {
	const files = await safeInvoke("open_current_file", {
		path: repository,
		filePath: path,
	});
	return files.at(0) ?? null;
}

/** A staged diff reads the index, and an operation that rewrites HEAD moves
 *  what every diff compares against, so any write under `.git` counts. An
 *  empty `changed` is a change whose extent the writer could not state, so
 *  it concerns everything. */
export function altersOpenFiles({
	changed,
	open,
}: {
	readonly changed: readonly string[];
	readonly open: readonly string[];
}): boolean {
	if (changed.length === 0) return true;

	return changed.some(
		(path) =>
			open.includes(path) || path === ".git" || path.startsWith(".git/"),
	);
}
