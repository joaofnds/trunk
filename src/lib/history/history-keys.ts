import type { FileHistoryVisit } from "./file-history-visit.svelte.js";

interface HistoryKeysView {
	readonly visit: FileHistoryVisit;
	readonly onshowcommit: (commit: string) => void;
}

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
