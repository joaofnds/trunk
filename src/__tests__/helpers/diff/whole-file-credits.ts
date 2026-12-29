import type { ComponentProps } from "svelte";
import type { CommandArguments } from "../../../lib/command-arguments.js";
import type { FileDiff, LineCredits } from "../../../lib/command-replies.js";
import { hunkWith, unchanged } from "../changed-file.js";
import { creditsReply } from "../credits-reply.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import type DiffPanel from "./controlled-diff-panel.svelte";
import { creditedCommitProps, mountOverTree } from "./credited-diff.js";
import { testDiff } from "./diff-panel-files.js";

export const WHOLE: FileDiff = {
	...testDiff,
	hunks: [
		{
			...hunkWith("@@ -1,3 +1,3 @@", [
				unchanged("import { foo } from 'bar';", 1),
				unchanged("const x = 2;", 2),
				unchanged("export { x };", 3),
			]),
			fingerprint: "whole",
		},
	],
};

export function answerWholeFile(
	host: RepositoryReadHost,
	unstaged: FileDiff | null,
) {
	host.seedResponse("diff_unstaged", unstaged);
	host.answers("line_credits", (args) =>
		wholeFileCredits(args, unstaged !== null),
	);
}

function wholeFileCredits(
	args: CommandArguments["line_credits"],
	addsTop: boolean,
): LineCredits {
	const { first, last } = args.lines;
	const reply = creditsReply(args, "Ana Lima");
	if (!addsTop || first > 1) return reply;

	const [run] = reply.runs;
	const rest =
		last > 1 ? [{ ...run, line: 2, count: last - 1, source_line: 8 }] : [];

	return {
		...reply,
		runs: [
			{ line: 1, count: 1, kind: "uncommitted", change: "unstaged" },
			...rest,
		],
	};
}

export function wholeFileProps(): ComponentProps<typeof DiffPanel> {
	return creditedCommitProps({
		file: WHOLE,
		commitDetail: null,
		kind: "current_file",
	});
}

export function mountWholeFile() {
	return mountOverTree(wholeFileProps());
}
