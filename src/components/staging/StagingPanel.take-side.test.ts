import { beforeEach, describe, expect, it } from "vitest";
import {
	conflictRegion,
	gitMergedRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	aConflict,
	REVISION,
	StagingHost,
} from "../../__tests__/helpers/staging-host.js";
import { fileRow } from "../../__tests__/helpers/staging-panel.js";
import type { MergeSides } from "../../lib/command-replies.js";
import StagingPanel from "./StagingPanel.svelte";

const SIDES: MergeSides = {
	revision: REVISION,
	current_label: null,
	incoming_label: null,
	base_oid: null,
	regions: [
		mergedRegion("a"),
		conflictRegion(["B-ours"], ["B-theirs"]),
		gitMergedRegion({
			ours: ["c", "d-ours", "e", "f", ""],
			theirs: ["c", "d", "e", "f-theirs", ""],
			merged: ["c", "d-ours", "e", "f-theirs", ""],
		}),
	],
};
const ALL_INCOMING = "a\nB-theirs\nc\nd-ours\ne\nf-theirs\n";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.stops({ op_type: "Merge" });
	host.holds({ conflicted: [aConflict("src/a.ts")] });
	host.seedResponse("get_merge_sides", SIDES);
});

describe(StagingPanel, () => {
	it.each([
		["Take All Current", "a\nB-ours\nc\nd-ours\ne\nf-theirs\n"],
		["Take All Incoming", ALL_INCOMING],
	])(
		"%s takes that side of the conflict and keeps the rest as git merged it",
		async (label, content) => {
			await host.open();

			await host.chooseOn(fileRow("src/a.ts"), label);

			expect(host.writes).toEqual([
				[
					"save_merge_result",
					{
						expectedRevision: REVISION,
						path: "/repo",
						filePath: "src/a.ts",
						content,
					},
				],
			]);
		},
	);

	it("offers neither side of a binary conflict", async () => {
		host.holds({
			conflicted: [
				{ ...aConflict("asset"), is_binary: true, can_take_sides: false },
			],
		});
		await host.open();

		await host.openMenuOn(fileRow("asset"));

		expect(
			host.contextMenu.items().filter(({ label }) => label.startsWith("Take")),
		).toEqual([
			{ label: "Take All Current", enabled: false },
			{ label: "Take All Incoming", enabled: false },
		]);
	});

	it("keeps the edited Output when the user declines to replace it", async () => {
		host.drafts("src/a.ts", "my edit");
		await host.open();

		await host.chooseOn(fileRow("src/a.ts"), "Take All Incoming");

		expect(host.dialog.questions).toEqual([
			expect.stringContaining("src/a.ts"),
		]);
		expect(host.draftOf("src/a.ts")).toBe("my edit");
		expect(host.writes).toEqual([]);
	});

	describe("when the file cannot be saved across volumes", () => {
		beforeEach(async () => {
			host.refuses("save_merge_result", {
				code: "merge_recovery_volume",
				message: "Different volumes.",
			});
			await host.open();
			await host.chooseOn(fileRow("src/a.ts"), "Take All Incoming");
		});

		it("leaves the chosen side in the merge editor with the reason", () => {
			const kept = host.mergePicks.get({ repo: "/repo", path: "src/a.ts" });

			expect(kept?.picks.typed).toBe(ALL_INCOMING);
			expect(kept?.refusalReason).toBe("Different volumes.");
		});

		it("says where to copy it from", () => {
			expect(errorsShown()).toEqual([
				expect.stringContaining(
					"Open src/a.ts in the merge editor and choose Copy draft.",
				),
			]);
		});
	});

	it("points to the file's stage action when the file was saved but not staged", async () => {
		host.refuses("save_merge_result", {
			code: "stage_failed",
			message: "Filter failed.",
			working_revision: "after write",
		});
		await host.open();

		await host.chooseOn(fileRow("src/a.ts"), "Take All Incoming");

		expect(errorsShown()).toEqual([
			expect.stringContaining(
				"Your resolution is in src/a.ts. Use + on that file",
			),
		]);
	});
});
