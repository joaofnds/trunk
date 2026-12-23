import type { FileHistoryVisit } from "./file-history-visit.svelte.js";

interface HistoryKeysView {
	readonly visit: FileHistoryVisit;
	readonly onshowcommit: (commit: string) => void;
}

/** Steps through the versions with the up and down arrows and through the
 *  files the chosen version's commit changed with the left and right ones,
 *  shows the chosen version's commit in the graph with Enter, and ends the
 *  visit with Escape, on the code the history was opened from. */
export function onHistoryKeys(view: HistoryKeysView) {
	return (event: KeyboardEvent) => {
		const act = actionOf(event.key, view);
		if (act === null) return;

		event.preventDefault();
		act();
	};
}

function actionOf(
	key: string,
	{ visit, onshowcommit }: HistoryKeysView,
): (() => void) | null {
	switch (key) {
		case "ArrowDown":
			return () => void visit.older();
		case "ArrowUp":
			return () => void visit.newer();
		case "ArrowRight":
			return visit.version === null ? null : () => void visit.nextFile();
		case "ArrowLeft":
			return visit.version === null ? null : () => void visit.previousFile();
		case "Enter": {
			const change = visit.chosenChange;
			return change === null ? null : () => onshowcommit(change.commit);
		}
		case "Escape":
			return () => visit.close();
		default:
			return null;
	}
}
