/** What git answers to a read of the lines `args` names, first to last: one run
 *  over all of them, made by a commit `author` wrote, or by no commit where
 *  `author` is null. */
export function blameReply(
	args: Record<string, unknown> | undefined,
	author: string | null,
) {
	const first = Number(args?.first);
	const count = Number(args?.last) - first + 1;
	if (author === null)
		return {
			runs: [
				{
					line: first,
					count,
					commit: null,
					source_path: "src/main.ts",
					source_line: first,
					credit: "changed",
				},
			],
			commits: {},
		};

	return {
		runs: [
			{
				line: first,
				count,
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
