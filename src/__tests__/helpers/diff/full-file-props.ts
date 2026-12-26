import type { ComponentProps } from "svelte";
import type FullFileView from "../../../components/diff/FullFileView.svelte";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../changed-file.js";
import { preferencesWith } from "./diff-preferences.js";
import { threadsWith } from "./diff-threads.js";
import { FakeFullFileCommands } from "./fake-full-file-commands.js";
import { plainLayout } from "./plain-layout.js";

type FullFileProps = ComponentProps<typeof FullFileView>;

export const modifiedFile = changedFile([
	hunkWith("@@ -10,2 +10,4 @@", [
		unchanged("context before", 10),
		added("added one", 11),
		added("added two", 12),
		removed("removed one", 11),
		added("added three", 13),
	]),
]);

export function fullFileProps(
	overrides: Partial<FullFileProps> = {},
): FullFileProps {
	return {
		takesComments: true,
		...plainLayout,
		threads: threadsWith({}),
		file: modifiedFile,
		preferences: preferencesWith({}),
		repoPath: "/repo",
		diffKind: "commit",
		keysActive: true,
		commands: new FakeFullFileCommands(),
		...overrides,
	};
}
