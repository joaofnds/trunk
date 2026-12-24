import { afterEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import { teardown } from "./harness/index.js";
import {
	commentRowsShown,
	FILE,
	openRepository,
	SIDES,
} from "./histories/uncommitted-line.js";

interface View {
	readonly view: string;
	readonly show: (app: AppDriver) => Promise<void>;
}

const VIEWS: View[] = [
	{ view: "inline", show: async () => {} },
	{ view: "side by side", show: (app) => app.diffPane.showSideBySide() },
	{ view: "full file", show: (app) => app.diffPane.showFullFile() },
];

const SIDES_IN_EVERY_VIEW = SIDES.flatMap((side) =>
	VIEWS.map((view) => ({ ...side, ...view })),
);

async function sendWholeFileComment(
	app: AppDriver,
	text: string,
): Promise<void> {
	await app.composer.commentOnFile();
	await app.composer.write(text);
	await app.composer.submit();
}

describe("a comment sent on an open working-tree diff", () => {
	afterEach(teardown);

	it.each(SIDES_IN_EVERY_VIEW)(
		"shows a whole-file comment in the $side diff, $view, without reselecting the file",
		async ({ open, show }) => {
			const app = await openRepository();
			await open(app);
			await show(app);

			await sendWholeFileComment(app, "split this file up");

			const rows = await commentRowsShown(app);
			expect(rows).toEqual([
				expect.stringMatching(/Whole file[\s\S]*split this file up/),
			]);
		},
	);

	it("shows a second whole-file comment on a snapshot the first one already uses", async () => {
		const app = await openRepository();
		await app.staging.openFile(FILE);
		await sendWholeFileComment(app, "split this file up");
		await commentRowsShown(app);

		await sendWholeFileComment(app, "and rename it");

		const shown = await app.elapseUntil(
			"the second comment in the diff",
			() => {
				const text = app.diffPane.commentRows().join("\n");
				return text.includes("and rename it") ? text : null;
			},
		);
		expect(shown).toContain("split this file up");
	});
});
