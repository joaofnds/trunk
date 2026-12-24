import type { LaneColor } from "../../lib/lane-color.js";
import type { TabStep } from "../../lib/tabs/tab-moves.js";

/** What a user asked of a tab group from its editor. */
export class TabGroupEdits {
	readonly names: string[] = [];
	readonly colors: LaneColor[] = [];
	readonly moves: TabStep[] = [];
	ungrouped = 0;
	groupsClosed = 0;
	closed = 0;
}
