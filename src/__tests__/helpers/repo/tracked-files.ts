import type { TrackedFile } from "../../../lib/command-replies.js";

export function tracked(
	path: string,
	{ changed }: Pick<TrackedFile, "changed"> = { changed: false },
): TrackedFile {
	return { path, changed };
}

export function pathsOf(files: readonly TrackedFile[]): string[] {
	return files.map((f) => f.path);
}
