export interface MarkedPath {
	readonly text: string;
	/** The letters a filter matched. */
	readonly positions: readonly number[];
}

export interface ShownPath {
	/** The leading folders there is no room for, up to and with their last slash. */
	readonly dropped: string;
	readonly kept: string;
	/** Counted from the start of the whole path, its dropped folders included. */
	readonly positions: readonly number[];
}

/** What stands in for the folders a path has dropped. */
export const DROPPED_FOLDERS = "…/";

/** Drops leading folders until the paths fit side by side in `room`, each time from
 *  the widest path that can spare one. A path keeps its last part whatever the room. */
export function dropFolders(
	paths: readonly MarkedPath[],
	room: number,
	widthOf: (text: string) => number,
): readonly ShownPath[] {
	let shown = paths.map(({ text, positions }) => ({
		dropped: "",
		kept: text,
		positions,
		width: widthOf(text),
	}));

	while (shown.reduce((total, path) => total + path.width, 0) > room) {
		const widest = shown
			.filter((path) => firstFolder(path.kept) !== "")
			.toSorted((a, b) => b.width - a.width)
			.at(0);
		if (widest === undefined) break;

		const folder = firstFolder(widest.kept);
		const kept = widest.kept.slice(folder.length);
		const shorter = {
			dropped: widest.dropped + folder,
			kept,
			positions: widest.positions,
			width: widthOf(DROPPED_FOLDERS + kept),
		};
		shown = shown.map((path) => (path === widest ? shorter : path));
	}

	return shown.map(({ dropped, kept, positions }) => ({
		dropped,
		kept,
		positions,
	}));
}

/** The folder that leads a path, with its slash, or nothing where the path is down to
 *  its last part. */
function firstFolder(path: string): string {
	const slash = path.indexOf("/");

	return slash < path.length - 1 ? path.slice(0, slash + 1) : "";
}
