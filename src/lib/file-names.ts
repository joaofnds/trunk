import { displayPath } from "./file-status.js";

/** A file as a short list names it: its base name, and the directories above it
 *  that tell it from another file of that name, empty where none does. */
export interface FileName {
	readonly name: string;
	readonly directory: string;
}

interface Named {
	readonly path: readonly string[];
	/** How many directories above the base name its short name reaches. */
	depth: number;
}

/** Names each file by its base name, reaching up into the directories above
 *  each pair of files that share one until every name differs. */
export function distinctFileNames(keys: readonly string[]): FileName[] {
	const files: Named[] = keys.map((key) => ({
		path: displayPath(key).split("/"),
		depth: 0,
	}));

	let reached = true;
	while (reached) {
		reached = false;
		for (const file of sharingNames(files)) {
			if (file.depth >= file.path.length - 1) continue;

			file.depth++;
			reached = true;
		}
	}

	return files.map((file) => ({
		name: file.path.at(-1) ?? "",
		directory: file.path.slice(-1 - file.depth, -1).join("/"),
	}));
}

function shortName(file: Named): string {
	return file.path.slice(-1 - file.depth).join("/");
}

/** The files whose short name another file shares. */
function sharingNames(files: readonly Named[]): Named[] {
	const counts = new Map<string, number>();
	for (const file of files) {
		const name = shortName(file);
		counts.set(name, (counts.get(name) ?? 0) + 1);
	}

	return files.filter((file) => (counts.get(shortName(file)) ?? 0) > 1);
}
