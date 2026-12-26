import { describe, expect, it } from "vitest";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { reviewJumpFor } from "./review-jump.js";

describe(reviewJumpFor, () => {
	it("targets the lines where the pinned block now starts", () => {
		const thread = new ThreadBuilder({ id: aThreadId("pinned") })
			.pinnedTo({ file_path: "src/untouched.ts", start_line: 4, end_line: 5 })
			.with({ resolved_start_line: 9 })
			.build();

		const jump = reviewJumpFor(thread);

		expect(jump).toEqual({
			commitOid: null,
			path: "src/untouched.ts",
			line: 9,
			side: "New",
		});
	});

	it("has no file target for a thread on a whole commit", () => {
		expect(reviewJumpFor(new ThreadBuilder().build())).toBeUndefined();
	});
});
