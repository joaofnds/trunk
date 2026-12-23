import type { FileDiff } from "../../lib/command-replies.js";
import { changedFile } from "./changed-file.js";

export function listedFile(path: string, pathBytes?: number[]): FileDiff {
	return { ...changedFile([], path), path_bytes: pathBytes };
}
