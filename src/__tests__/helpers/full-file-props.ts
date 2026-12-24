import type { ComponentProps } from "svelte";
import type FullFileView from "../../components/diff/FullFileView.svelte";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "./changed-file.js";
import { preferencesWith } from "./diff-preferences.js";
import { threadsWith } from "./diff-threads.js";
import { plainLayout } from "./plain-layout.js";

type FullFileProps = ComponentProps<typeof FullFileView>;

/** An unchanged line, two added, one removed and one more added. */
export const modifiedFile = changedFile([
	hunkWith("@@ -10,2 +10,4 @@", [
		unchanged("context before", 10),
		added("added one", 11),
		added("added two", 12),
		removed("removed one", 11),
		added("added three", 13),
	]),
]);

/** A commit's diff of `modifiedFile`, shown whole and taking comments. */
export function fullFileProps(
	overrides: Partial<FullFileProps> = {},
): FullFileProps {
	return {
		takesComments: true,
		...plainLayout,
		threads: threadsWith({}),
		fileDiffs: [modifiedFile],
		preferences: preferencesWith({}),
		repoPath: "/repo",
		diffKind: "commit",
		keysActive: true,
		oncommentfullfile: () => {},
		onextendcomment: () => {},
		linesHistory: () => null,
		...overrides,
	};
}
