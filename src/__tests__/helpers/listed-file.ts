import type { FileDiff } from "../../lib/command-replies.js";

export function listedFile(path: string, pathBytes?: number[]): FileDiff {
	return {
		path,
		path_bytes: pathBytes,
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
	};
}
