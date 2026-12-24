import type {
	DiffStatus,
	FileDiff,
	FileStatus,
	FileStatusType,
	WorkingTreeStatus,
} from "../command-replies.js";

const LISTED_AS: Record<DiffStatus, FileStatusType> = {
	Added: "New",
	Deleted: "Deleted",
	Modified: "Modified",
	Renamed: "Renamed",
	Untracked: "New",
	Typechange: "Typechange",
	Conflicted: "Conflicted",
	Unknown: "Modified",
};

/** The status a file list shows for `status`, a diff's own. */
export function fileStatusOf(status: DiffStatus): FileStatusType {
	return LISTED_AS[status];
}

declare const keyed: unique symbol;

/** What tells a file apart from another whose name reads the same, since Git
 *  can name a file in bytes that are not text. */
export type FileKey = string & { readonly [keyed]: true };

// Git forbids NUL in paths, so ordinary names keep their existing key even
// when they spell exactly the same text as another name's byte escapes.
export function pathKey(path: string, bytes?: readonly number[]): FileKey {
	return (bytes ? `${path}\0${JSON.stringify(bytes)}` : path) as FileKey;
}

export function fileKey(
	file: Pick<FileStatus, "path" | "path_bytes">,
): FileKey {
	return pathKey(file.path, file.path_bytes);
}

export function atEitherPath(
	files: readonly FileDiff[],
	key: FileKey,
): FileDiff | undefined {
	return (
		files.find((file) => fileKey(file) === key) ??
		files.find(
			(file) =>
				file.old_path !== null &&
				pathKey(file.old_path, file.old_path_bytes) === key,
		)
	);
}

export function displayPath(key: FileKey): string {
	const delimiter = key.indexOf("\0");
	return delimiter < 0 ? key : key.slice(0, delimiter);
}

export function gitPathArgument(key: FileKey): string | number[] {
	const delimiter = key.indexOf("\0");
	return delimiter < 0 ? key : JSON.parse(key.slice(delimiter + 1));
}

/** The files in a folder, named by its key. */
export function filesUnder<File extends FileStatus>(
	files: readonly File[],
	directory: FileKey,
): File[] {
	const folder = gitPathArgument(directory);
	const encoder = new TextEncoder();
	const bytes = typeof folder === "string" ? encoder.encode(folder) : folder;
	return files.filter((file) => {
		if (typeof folder === "string" && !file.path_bytes) {
			return file.path.startsWith(`${folder}/`);
		}

		const path = file.path_bytes ?? encoder.encode(file.path);
		return (
			path[bytes.length] === 47 && bytes.every((byte, i) => path[i] === byte)
		);
	});
}

export function toFileStatusList(fileDiffs: readonly FileDiff[]): FileStatus[] {
	return fileDiffs.map((fd) => ({
		path: fd.path,
		old_path: fd.old_path,
		...(fd.path_bytes && { path_bytes: fd.path_bytes }),
		...(fd.old_path_bytes && { old_path_bytes: fd.old_path_bytes }),
		status: fileStatusOf(fd.status),
		is_binary: fd.is_binary,
	}));
}

/** Whether two status reads list the same files, each in the same section
 *  with the same status. */
export function listsSameFiles(
	before: WorkingTreeStatus,
	after: WorkingTreeStatus,
): boolean {
	return listingOf(before) === listingOf(after);
}

function listingOf(status: WorkingTreeStatus): string {
	const sections = [status.unstaged, status.staged, status.conflicted];

	return JSON.stringify(
		sections.map((files) => files.map((file) => [fileKey(file), file.status])),
	);
}
