import type { DiffHunks } from "../../lib/diff/hunk-layout.js";
import { FakeHunkCommands } from "./fake-hunk-commands.js";
import { FakeSelectedLines } from "./fake-selected-lines.js";

/** Hunks no line of which is selected, on a commit that merges nothing, save
 *  what a test names. */
export function hunksWith(overrides: Partial<DiffHunks>): DiffHunks {
	return {
		context: undefined,
		selection: new FakeSelectedLines(),
		selectionActions: null,
		isMerge: false,
		commands: new FakeHunkCommands(),
		...overrides,
	};
}
