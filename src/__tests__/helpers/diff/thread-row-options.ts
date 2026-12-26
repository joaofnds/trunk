import type { Thread } from "../../../lib/command-replies.js";
import type { BuildOptions } from "../../../lib/diff/build-diff-rows.js";
import { PATH } from "../changed-file.js";
import { rowOptions } from "../diff-row-fixture.js";
import { aThreadId } from "../review-ids.js";
import { ThreadBuilder } from "../thread-builder.js";

export const OPEN_ONLY = { states: ["open" as const], stale: true };

export function pinnedOptions(
	resolvedStartLine: number | null,
	endLine = 2,
): BuildOptions {
	const thread = new ThreadBuilder({ id: aThreadId("p1") })
		.pinnedTo({ file_path: PATH, start_line: 2, end_line: endLine })
		.with({ resolved_start_line: resolvedStartLine })
		.build();

	return rowOptions({
		comments: [thread],
	});
}

export function hunkOptions(
	comments: readonly Thread[],
	reviewFilter: BuildOptions["reviewFilter"] = OPEN_ONLY,
): BuildOptions {
	return rowOptions({ content: "hunk", comments, reviewFilter });
}
