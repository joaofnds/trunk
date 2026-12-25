import type { CommandArguments } from "../../lib/command-arguments.js";
import type {
	LineCredits,
	UncommittedChangeKind,
} from "../../lib/command-replies.js";

/** What the backend answers to a read of the lines from `first` to
 *  `last`: one run over all of them, made by a commit `author` wrote, or written
 *  by the uncommitted `change` where `author` is null. */
export function creditsReply(
	{ first, last }: CommandArguments["line_credits"],
	author: string | null,
	change: UncommittedChangeKind = "staged",
): Extract<LineCredits, { status: "credited" }> {
	const count = last - first + 1;
	if (author === null) {
		return {
			status: "credited",
			runs: [{ line: first, count, kind: "uncommitted", change }],
			commits: {},
		};
	}

	return {
		status: "credited",
		runs: [
			{
				line: first,
				count,
				kind: "committed",
				commit: "5eed",
				source_path: "src/old-main.ts",
				source_line: 7,
				credit: "changed",
				before: { commit: "fade", path: "src/main.ts" },
			},
		],
		commits: {
			"5eed": {
				summary: "Back off before retrying",
				author_name: author,
				author_email: "dev@example.com",
				author_timestamp: 1_765_000_000,
				committer_name: author,
				committer_email: "dev@example.com",
				committer_timestamp: 1_765_000_000,
				boundary: false,
			},
		},
	};
}
