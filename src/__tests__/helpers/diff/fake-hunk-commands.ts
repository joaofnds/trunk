import type {
	HunkCommands,
	HunkPart,
} from "../../../lib/diff/hunk-commands.js";
import type { HunkPlace } from "../../../lib/diff/line-selection.svelte.js";
import type { StagingAction } from "../../../lib/staging/working-tree-file.js";

export class FakeHunkCommands implements HunkCommands {
	readonly asked: {
		readonly command: StagingAction | "comment";
		readonly part: HunkPart;
		readonly place: HunkPlace;
	}[] = [];

	readonly busy: boolean;

	constructor({ busy } = { busy: false }) {
		this.busy = busy;
	}

	change(command: StagingAction, part: HunkPart, place: HunkPlace): void {
		this.asked.push({ command, part, place });
	}

	comment(part: HunkPart, place: HunkPlace): void {
		this.asked.push({ command: "comment", part, place });
	}
}
