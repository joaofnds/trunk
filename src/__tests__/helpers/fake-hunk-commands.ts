import type { HunkCommands, HunkPart } from "../../lib/diff/hunk-commands.js";
import type { HunkPlace } from "../../lib/diff/line-selection.svelte.js";
import type { StagingAction } from "../../lib/staging/working-tree-file.js";

/** Records what it is asked to do to which hunk, and does none of it. */
export class FakeHunkCommands implements HunkCommands {
	readonly busy = false;
	readonly asked: {
		readonly command: StagingAction | "comment";
		readonly part: HunkPart;
		readonly place: HunkPlace;
	}[] = [];

	change(command: StagingAction, part: HunkPart, place: HunkPlace): void {
		this.asked.push({ command, part, place });
	}

	comment(part: HunkPart, place: HunkPlace): void {
		this.asked.push({ command: "comment", part, place });
	}
}
