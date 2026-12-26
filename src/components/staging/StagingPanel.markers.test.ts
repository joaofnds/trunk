import { beforeEach, describe, expect, it } from "vitest";
import { aConflict } from "../../__tests__/helpers/factories.js";
import { aMerge } from "../../__tests__/helpers/operations.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	resolutionsOf,
	StagingHost,
} from "../../__tests__/helpers/staging/staging-host.js";
import {
	fileRow,
	folderRow,
	pressOn,
} from "../../__tests__/helpers/staging/staging-panel.js";
import StagingPanel from "./StagingPanel.svelte";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.stops(aMerge());
	host.holds({ conflicted: [aConflict("src/a.ts")] });
	host.findsMarkersIn("src/a.ts");
});

describe(StagingPanel, () => {
	describe("when a conflicted file still holds conflict markers", () => {
		it("asks before Mark All Resolved stages it", async () => {
			await host.open();

			await press("Mark All Resolved");

			expect(host.dialog.questions).toEqual([
				"This file still holds conflict markers:\n\nsrc/a.ts\n\nMark it resolved anyway? The markers will be committed as content.",
			]);
			expect(host.dialog.confirmButtons).toEqual(["Mark Resolved"]);
			expect(host.writes).toEqual([]);
		});

		it("asks before the file's own action stages it", async () => {
			await host.open();

			await pressOn(fileRow("src/a.ts"), "Stage file");

			expect(host.dialog.questions).toHaveLength(1);
			expect(host.writes).toEqual([]);
		});

		it("asks before a folder's Resolve All stages it", async () => {
			await host.open({ treeViewEnabled: true });

			await host.chooseOn(folderRow("src (1)"), "Resolve All (1)");

			expect(host.dialog.questions).toHaveLength(1);
			expect(host.writes).toEqual([]);
		});

		it("gives each file one line, whatever its name holds", async () => {
			const paths = ["a\nMark it resolved?.ts", "b.ts"];
			host.holds({ conflicted: paths.map(aConflict) });
			host.findsMarkersIn(...paths);
			await host.open();

			await press("Mark All Resolved");

			expect(host.dialog.questions).toEqual([
				"These files still hold conflict markers:\n\na�Mark it resolved?.ts\nb.ts\n\nMark them resolved anyway? The markers will be committed as content.",
			]);
		});

		it("stages it once the user confirms", async () => {
			host.dialog.confirms();
			await host.open();

			await press("Mark All Resolved");

			expect(host.writes).toEqual([
				[
					"mark_conflicts_resolved",
					{ path: "/repo", files: resolutionsOf("src/a.ts") },
				],
			]);
		});

		describe("and it changes on disk during the warning", () => {
			beforeEach(async () => {
				host.drafts("src/a.ts", "keep my output");
				host.dialog.confirms();
				host.refuses("mark_conflicts_resolved", {
					code: "conflict_changed",
					message: "Working file changed",
				});
				await host.open();
				await press("Mark All Resolved");
			});

			it("sends the revision the user was asked about", () => {
				expect(host.dialog.questions).toHaveLength(2);
				expect(host.writes).toEqual([
					[
						"mark_conflicts_resolved",
						{ path: "/repo", files: resolutionsOf("src/a.ts") },
					],
				]);
			});

			it("keeps what the user typed and says why nothing was staged", () => {
				expect(host.draftOf("src/a.ts")).toBe("keep my output");
				expect(errorsShown()).toEqual(["Working file changed"]);
			});
		});
	});

	it("marks a file without markers resolved without asking", async () => {
		host.findsMarkersIn();
		await host.open();

		await press("Mark All Resolved");

		expect(host.dialog.questions).toEqual([]);
		expect(host.writes).toHaveLength(1);
	});
});
