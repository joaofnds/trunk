import type { FileStatus } from "../../lib/command-replies.js";
import { makeFile } from "./factories.js";

export function listedFile(
	path: string,
	pathBytes?: readonly number[],
): FileStatus {
	return {
		...makeFile(path),
		...(pathBytes && { path_bytes: pathBytes }),
	};
}
