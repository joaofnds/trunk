import type { MarkdownDiff } from "../../../lib/command-replies.js";
import { rowUnderComment } from "../../../lib/diff/rendered-place.js";
import type { ComposerPlace } from "../../../lib/review/composer-place.js";
import {
	aChange,
	anAddition,
	aParagraph,
	aRemoval,
	rowText,
} from "./markdown-rows.js";

type Place = Pick<ComposerPlace, "side" | "startLine" | "endLine"> &
	Partial<ComposerPlace>;

export function rowUnderPlace(
	place: Place,
	rewrites: Partial<MarkdownDiff> = {},
) {
	const row = rowUnderComment(
		{
			rows: [
				aRemoval("removed", { first: 2, last: 3, anchor: 1 }),
				aChange("changed", 5, 8),
				aParagraph("kept", 10),
				anAddition("added", 12),
				aParagraph("last", 14),
			],
			whitespaceOnly: false,
			changedLines: [6, 12],
			...rewrites,
		},
		{ path: "README.md", wholeFile: false, ...place },
	);

	return row && rowText(row);
}
