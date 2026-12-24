import { describe, expect, it } from "vitest";
import {
	aPinnedThread,
	aThread,
} from "../../__tests__/helpers/thread-fixture.js";
import { reviewJumpFor } from "./review-jump.js";

describe(reviewJumpFor, () => {
	it("targets the lines where the pinned block now starts", () => {
		const thread = aPinnedThread({
			id: "pinned",
			filePath: "src/untouched.ts",
			startLine: 4,
			endLine: 5,
			resolvedStartLine: 9,
		});

		const jump = reviewJumpFor(thread);

		expect(jump).toEqual({
			commitOid: null,
			path: "src/untouched.ts",
			line: 9,
			side: "New",
		});
	});

	it("has no file target for a thread on a whole commit", () => {
		expect(
			reviewJumpFor(aThread({ anchor: null, content_pin: null })),
		).toBeUndefined();
	});
});
