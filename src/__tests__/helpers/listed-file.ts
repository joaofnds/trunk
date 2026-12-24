import type { FileDiff } from "../../lib/command-replies.js";
import { changedFile } from "./changed-file.js";

export function listedFile(
	path: string,
	pathBytes?: readonly number[],
): FileDiff {
	return {
		...changedFile([], path),
		...(pathBytes && { path_bytes: pathBytes }),
	};
}
