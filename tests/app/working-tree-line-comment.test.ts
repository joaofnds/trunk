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

			await app.composer.selectNewLine(6);
			await app.composer.commentOnHunk(0);
			await app.composer.write("this line needs a look");
			await app.composer.submit();

			const rows = await commentRowsShown(app);
			expect(rows).toEqual([
				expect.stringMatching(/L6 [\s\S]*this line needs a look/),
			]);
		},
	);

	it.each(SIDES)(
		"shows a line comment sent from the $side file shown whole",
		async ({ open }) => {
			const app = await openRepository();
			await open(app);
			await app.diffPane.showFullFile();

			await app.composer.selectNewLine(6);
			await app.composer.commentOnSelection();
			await app.composer.write("this line needs a look");
			await app.composer.submit();

			const rows = await commentRowsShown(app);
			expect(rows).toEqual([
				expect.stringMatching(/L6 [\s\S]*this line needs a look/),
			]);
		},
	);
});
