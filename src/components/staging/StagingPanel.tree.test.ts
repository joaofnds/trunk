import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aConflict, makeFile } from "../../__tests__/helpers/factories.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { StagingHost } from "../../__tests__/helpers/staging/staging-host.js";
import {
	filesIn,
	filesListed,
	filterFiles,
} from "../../__tests__/helpers/staging/staging-panel.js";
import StagingPanel from "./StagingPanel.svelte";

const FOLD_ALL = "Collapse all directories";
const UNFOLD_ALL = "Expand all directories";
const STAGED = /^Staged files/;

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.holds({
		unstaged: [makeFile("README.md")],
		staged: [makeFile("src/main.ts", "New")],
	});
});

describe(StagingPanel, () => {
	it("folds every folder at once and keeps the focus on the button", async () => {
		await host.open({ treeViewEnabled: true });
		const button = screen.getByRole("button", { name: FOLD_ALL });
		button.focus();

		await fireEvent.click(button);

		expect(filesListed()).toEqual(["README.md"]);
		expect(button).toHaveAccessibleName(UNFOLD_ALL);
		expect(button).toHaveFocus();
	});

	it.each([
		{ shown: "the tree", treeViewEnabled: true, checked: "true" },
		{ shown: "the list", treeViewEnabled: false, checked: "false" },
	])(
		"says whether the tree view is on while it shows $shown",
		async ({ treeViewEnabled, checked }) => {
			await host.open({ treeViewEnabled });

			expect(screen.getByRole("switch", { name: "Tree view" })).toHaveAttribute(
				"aria-checked",
				checked,
			);
		},
	);

	it("asks for the list view from the switch", async () => {
		let asked = 0;
		await host.open({
			treeViewEnabled: true,
			ontreeviewtoggle: () => asked++,
		});

		await fireEvent.click(screen.getByRole("switch", { name: "Tree view" }));

		expect(asked).toBe(1);
	});

	it("lists every file of a folded folder in the list view, with no folders to fold", async () => {
		const view = await host.open({ treeViewEnabled: true });
		await press(FOLD_ALL);

		await view.rerender({ treeViewEnabled: false });

		expect(filesListed()).toEqual(["README.md", "src/main.ts"]);
		expect(screen.getByRole("switch", { name: "Tree view" })).toBeVisible();
		expect(screen.getByRole("button", { name: UNFOLD_ALL })).toBeDisabled();
	});

	it("keeps both controls in a narrow header", async () => {
		stubLayout({ width: 200, height: 700 });

		await host.open({ treeViewEnabled: true });

		expect(screen.getByRole("button", { name: FOLD_ALL })).toBeVisible();
		expect(screen.getByRole("switch", { name: "Tree view" })).toBeVisible();
	});

	it("keeps a section folded in the list view folded in the tree view", async () => {
		const view = await host.open();
		await press(STAGED);

		await view.rerender({ treeViewEnabled: true });

		expect(filesIn("staged")).toEqual([]);
	});

	it("keeps folders folded when their section folds and reopens", async () => {
		await host.open({ treeViewEnabled: true });
		await press(FOLD_ALL);

		await press(STAGED);
		await press(STAGED);

		expect(filesIn("staged")).toEqual([]);
	});

	it("opens the folders of a folded section with the rest", async () => {
		await host.open({ treeViewEnabled: true });
		await press(FOLD_ALL);
		await press(STAGED);

		await press(UNFOLD_ALL);
		await press(STAGED);

		expect(filesIn("staged")).toEqual(["src/main.ts"]);
	});

	it("folds the folders of a folded section with the rest", async () => {
		await host.open({ treeViewEnabled: true });
		await press(STAGED);

		await press(FOLD_ALL);
		await press(STAGED);

		expect(filesIn("staged")).toEqual([]);
	});

	it("opens the folders of all three sections at once", async () => {
		host.holds({
			unstaged: [makeFile("src/main.ts"), makeFile("src/deep/one.ts")],
			staged: [makeFile("docs/guide.md", "New")],
			conflicted: [aConflict("lib/merge.ts")],
		});
		await host.open({ treeViewEnabled: true });
		await press(FOLD_ALL);

		await press(UNFOLD_ALL);

		expect(filesListed().toSorted()).toEqual([
			"docs/guide.md",
			"lib/merge.ts",
			"src/deep/one.ts",
			"src/main.ts",
		]);
	});

	describe("when a filter matches a file in a folded folder", () => {
		beforeEach(async () => {
			await host.open({ treeViewEnabled: true });
			await press(FOLD_ALL);
			await filterFiles("main");
		});

		it("opens the folder", () => {
			expect(filesListed()).toEqual(["src/main.ts"]);
		});

		it("folds it again once the filter closes", async () => {
			await press("Close filter files");

			expect(filesListed()).toEqual(["README.md"]);
		});
	});
});
