import type { FileStatus, GitPath } from "../command-replies.js";
import { SLASH } from "./file-path.js";

declare const keyed: unique symbol;

/** Git can name a file in bytes that are not text, so two files' names can read
 *  the same. The type hides that a key is a string, since a key shown as a path
 *  or sent as one is wrong for such a file. */
export interface FileKey {
	readonly [keyed]: true;
}

// Git forbids NUL in paths, so ordinary names keep their existing key even
// when they spell exactly the same text as another name's byte escapes.
export function pathKey(path: string, bytes?: readonly number[]): FileKey {
	const key: unknown = bytes ? `${path}\0${JSON.stringify(bytes)}` : path;
	return key as FileKey;
}

export function fileKey(
	file: Pick<FileStatus, "path" | "path_bytes">,
): FileKey {
	return pathKey(file.path, file.path_bytes);
}

export function atEitherPath(
	files: readonly FileStatus[],
	key: FileKey,
): FileStatus | undefined {
	return (
		files.find((file) => fileKey(file) === key) ??
		files.find(
			(file) =>
				file.old_path !== null &&
				pathKey(file.old_path, file.old_path_bytes) === key,
		)
	);
}

function partsOf(key: FileKey) {
	const written: unknown = key;
	const text = String(written);
	const delimiter = text.indexOf("\0");
	if (delimiter < 0) return { path: text };

	return { path: text.slice(0, delimiter), bytes: text.slice(delimiter + 1) };
}

export function displayPath(key: FileKey): string {
	return partsOf(key).path;
}

/** Null where the name is not text, since some values hold a path as text. */
export function textPath(key: FileKey): string | null {
	const { path, bytes } = partsOf(key);
	return bytes === undefined ? path : null;
}

export function gitPathArgument(key: FileKey): GitPath {
	const { path, bytes } = partsOf(key);
	return bytes === undefined ? path : JSON.parse(bytes);
}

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
			path[bytes.length] === SLASH && bytes.every((byte, i) => path[i] === byte)
		);
	});
}
