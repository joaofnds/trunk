import type { FileDiff } from "../../../lib/command-replies.js";
import { testDiff } from "./diff-panel-files.js";
import { showDiff } from "./shown-diff.js";

export async function showAcrossMissingNewline(
	overrides: Record<string, unknown> = {},
) {
	const hunk = testDiff.hunks[0];
	const replacement: FileDiff = {
		...testDiff,
		hunks: [
			{
				...hunk,
				lines: [
					hunk.lines[1],
					{
						origin: "NoNewline",
						content: "\\ No newline at end of file",
						old_lineno: null,
						new_lineno: null,
						spans: [],
						pairing: { kind: "unknown" },
					},
					hunk.lines[2],
				],
			},
		],
	};
	await showDiff({
		file: replacement,
		kind: "unstaged",
		repoPath: "/repo",
		...overrides,
	});
}
