export interface MarkedPath {
	readonly text: string;
	readonly matchedPositions: readonly number[];
}

export interface ShownPath {
	/** The leading folders there is no room for, up to and with their last slash. */
	readonly dropped: string;
	readonly kept: string;
	/** Counted from the start of the whole path, its dropped folders included. */
	readonly matchedPositions: readonly number[];
}

export const DROPPED_FOLDERS_MARK = "…/";

/** A path keeps its last part whatever the room. */
export function dropFolders(
	paths: readonly MarkedPath[],
	room: number,
	widthOf: (text: string) => number,
): readonly ShownPath[] {
	let shown = paths.map(({ text, matchedPositions }) => ({
		dropped: "",
		kept: text,
		matchedPositions,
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
			matchedPositions: widest.matchedPositions,
			width: widthOf(DROPPED_FOLDERS_MARK + kept),
		};
		shown = shown.map((path) => (path === widest ? shorter : path));
	}

	return shown.map(({ dropped, kept, matchedPositions }) => ({
		dropped,
		kept,
		matchedPositions,
	}));
}

function firstFolder(path: string): string {
	const slash = path.indexOf("/");

	return slash < path.length - 1 ? path.slice(0, slash + 1) : "";
}
