import { describe, expect, it } from "vitest";
import {
	added,
	noNewlineMarker,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { commentOffers, takesNewComment } from "./comment-offers.js";

const OPEN = { kind: "open" };
const NONE = { kind: "none" };

const onCommit = { kind: "commit", path: "a.ts", byteEscaped: false } as const;

describe(commentOffers, () => {
	it.each(["commit", "unstaged", "staged"] as const)(
		"takes a comment anywhere in a %s diff",
		(kind) => {
			const shown = { ...onCommit, kind };

			expect(
				commentOffers({ reviewTakesComments: true, merge: false, shown }),
			).toEqual({
				file: OPEN,
				hunk: OPEN,
				fullFile: OPEN,
			});
		},
	);

	it.each([false, true])(
		"takes no comment on a current file as a whole, its path escaped: %s",
		(byteEscaped) => {
			const shown = { ...onCommit, kind: "current_file", byteEscaped } as const;

			const offers = commentOffers({
				reviewTakesComments: true,
				merge: false,
				shown,
			});

			expect(offers.file).toEqual(NONE);
		},
	);

	it("takes a comment on the lines of a current file", () => {
		const shown = { ...onCommit, kind: "current_file" } as const;

		const offers = commentOffers({
			reviewTakesComments: true,
			merge: false,
			shown,
		});

		expect(offers.fullFile).toEqual(OPEN);
	});

	it("says why a merge's hunks take none, and leaves its whole file open", () => {
		const offers = commentOffers({
			reviewTakesComments: true,
			merge: true,
			shown: onCommit,
		});

		expect(offers).toEqual({
			file: OPEN,
			hunk: {
				kind: "refused",
				reason: "Diff comments aren't available on merge commits",
			},
			fullFile: OPEN,
		});
	});

	it("says once why a path that is not UTF-8 takes none", () => {
		const shown = { ...onCommit, byteEscaped: true };

		expect(
			commentOffers({ reviewTakesComments: true, merge: false, shown }),
		).toEqual({
			file: { kind: "refused", reason: "Comments require a UTF-8 file path" },
			hunk: NONE,
			fullFile: NONE,
		});
	});

	it.each([
		["the review takes no comment", false, "a.ts"],
		["no one file is shown", true, null],
	])("offers nothing where %s", (_, reviewTakesComments, path) => {
		const shown = { ...onCommit, path };

		expect(commentOffers({ reviewTakesComments, merge: true, shown })).toEqual({
			file: NONE,
			hunk: NONE,
			fullFile: NONE,
		});
	});
});

describe(takesNewComment, () => {
	it.each([
		{ kind: "commit", given: added("a", 12), takes: true },
		{ kind: "commit", given: removed("a", 7), takes: true },
		{ kind: "commit", given: unchanged("a", 44, 45), takes: true },
		{ kind: "unstaged", given: unchanged("a", 44, 45), takes: true },
		{ kind: "unstaged", given: added("a", 12), takes: true },
		{ kind: "unstaged", given: removed("a", 7), takes: false },
		{ kind: "staged", given: removed("a", 7), takes: true },
		{ kind: "commit", given: noNewlineMarker(), takes: false },
	] as const)(
		"on a $given.origin line of a $kind diff is $takes",
		({ kind, given, takes }) => {
			expect(takesNewComment(kind, given)).toBe(takes);
		},
	);
});
