import { render } from "@testing-library/svelte";
import type { FileDiff, Thread } from "../../../lib/command-replies.js";
import type { DiffListHandle } from "../../../lib/diff/diff-list-handle.js";
import type { VirtualizedDiff } from "../../../lib/diff/virtualized-diff.svelte.js";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../changed-file.js";
import { clockContext } from "../clock-context.js";
import VirtualizedDiffHost from "./virtualized-diff-host.svelte";

const modifiedFile: FileDiff = changedFile([
	hunkWith("@@ -10,4 +10,4 @@", [
		unchanged("context before", 10),
		added("added one", 11),
		removed("removed", 11),
		unchanged("after", 12),
		unchanged("last", 13),
	]),
]);

interface HostProps {
	readonly layout: "inline" | "split";
	readonly file: FileDiff;
	readonly wordWrap: boolean;
	readonly comments?: readonly Thread[];
	readonly list?: DiffListHandle | null;
	readonly numberColumns?: 1 | 2;
	readonly blameColumn?: boolean;
	readonly onready: (virtualized: VirtualizedDiff) => void;
}

export function mountVirtualizedDiff(overrides: Partial<HostProps> = {}) {
	let virtualized!: VirtualizedDiff;
	const props: HostProps = {
		layout: "inline",
		file: modifiedFile,
		wordWrap: false,
		onready: (created) => {
			virtualized = created;
		},
		...overrides,
	};
	const rendered = render(VirtualizedDiffHost, {
		props,
		context: clockContext(),
	});

	return { ...rendered, props, vd: virtualized };
}
