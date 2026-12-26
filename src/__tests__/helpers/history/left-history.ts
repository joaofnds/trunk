import type { ShownFile } from "../../../lib/files/shown-file.js";
import type {
	FileHistoryVisit,
	KeptHistory,
} from "../../../lib/history/file-history-visit.svelte.js";
import type { PressTarget } from "../../../lib/history/history-press.svelte.js";

export const pressFile = (shown: ShownFile): PressTarget => ({
	kind: "file",
	shown,
});

export function leaveHistory(visit: FileHistoryVisit): KeptHistory {
	const { kept } = visit;
	if (kept === null) throw new Error("no history is open to leave");

	visit.close();

	return kept;
}
