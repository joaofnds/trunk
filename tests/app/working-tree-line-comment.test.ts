import { afterEach, describe, expect, it } from "vitest";
import { teardown } from "./harness/index.js";
import {
	commentRowsShown,
	openRepository,
	SIDES,
} from "./histories/uncommitted-line.js";

describe("a line comment sent on an open working-tree diff", () => {
	afterEach(teardown);

	it.each(SIDES)(
		"shows a line comment in the $side diff without reselecting the file",
		async ({ open }) => {
			const app = await openRepository();
			await open(app);

			await app.review.selectNewLine(6);
			await app.review.commentOnHunk(0);
			await app.review.write("this line needs a look");
			await app.review.submit();

			const rows = await commentRowsShown(app);
			expect(rows).toEqual([
				expect.stringMatching(/L6 [\s\S]*this line needs a look/),
			]);
		},
	);
});
