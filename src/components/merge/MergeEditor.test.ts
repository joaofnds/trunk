import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { makeMergeSides } from "../../__tests__/helpers/factories.js";
import {
	restoreLayout,
	setLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { click, pane } from "../../__tests__/helpers/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge-editor-host.js";
import { drawPageIn, isChosen } from "../../__tests__/helpers/page-fonts.js";
import { press } from "../../__tests__/helpers/press-button.js";
import MergeEditor from "./MergeEditor.svelte";

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
});

function pathButton(): HTMLElement {
	return screen.getByRole("button", { name: "Path actions for src/theme.ts" });
}

describe(MergeEditor, () => {
	it("says it is loading until the file's sides arrive", async () => {
		host.holdNextReply("get_merge_sides");

		await host.open();

		expect(screen.getByText("Loading merge editor...")).toBeVisible();
	});

	it("closes from its close button", async () => {
		await host.open();

		await press("Close merge editor");

		expect(host.closed).toBe(1);
	});

	it("puts the file's controls above its sides", async () => {
		await host.open();

		const controls = screen.getByRole("region", {
			name: "Merge file controls",
		});

		expect(
			controls.compareDocumentPosition(pane("current")) &
				Node.DOCUMENT_POSITION_FOLLOWING,
		).toBeTruthy();
	});

	it.each([
		"Show conflicts with context",
		"Show invisible characters",
		"Toggle word wrap",
	])(
		"draws %s among them as a small icon with its name in a tip",
		async (name) => {
			await host.open();

			const controls = screen.getByRole("region", {
				name: "Merge file controls",
			});
			const button = within(controls).getByRole("button", { name });

			expect(button).toHaveClass(
				"h-control-sm",
				"w-control-sm",
				"border-transparent",
			);
			expect(button.textContent?.trim()).toBe("");
			expect(button.querySelector("svg")).toBeVisible();
			expect(button).toHaveAttribute("data-tooltip", name);
		},
	);

	it.each(["Reset merge selections", "Close merge editor"])(
		"draws %s as a small icon",
		async (name) => {
			await host.open();

			expect(screen.getByRole("button", { name })).toHaveClass("w-control-sm");
		},
	);

	it.each([
		["Take All Current", "bg-accent-bg"],
		["Take All Incoming", "bg-merge-incoming-bg"],
		["Save and Mark Resolved", "bg-success-bg"],
	])("paints %s with %s", async (name, tone) => {
		await host.open();

		expect(screen.getByRole("button", { name })).toHaveClass(tone);
	});

	it("names each side's revision in a lane chip", async () => {
		host.holds({
			...makeMergeSides(),
			current_label: "main",
			incoming_label: "feature",
		});

		await host.open();

		expect(screen.getByText("main").parentElement).toHaveClass("chip-lane");
		expect(screen.getByText("feature").parentElement).toHaveClass("chip-lane");
	});

	it("names the keys that step between conflicts and save", async () => {
		await host.open();

		expect(screen.getByText("previous / next conflict")).toBeVisible();
		expect(screen.getByText("save and mark resolved")).toBeVisible();
	});

	it("disables word wrap once the font chosen is not fixed-pitch", async () => {
		onTestFinished(restoreLayout);
		stubLayout({
			width: 900,
			height: 400,
			measure: (el) =>
				el.textContent?.startsWith("WW") && isChosen("monospace")
					? { width: 1200 }
					: undefined,
		});
		await host.open();
		const wrap = screen.getByRole("button", { name: "Toggle word wrap" });
		expect(wrap).not.toHaveAttribute("aria-disabled");

		await drawPageIn({ monospace: "Proportional" });

		expect(wrap).toHaveAttribute("aria-disabled", "true");
		expect(wrap).toHaveAccessibleDescription(
			"Word wrap needs a fixed-pitch diff font",
		);
	});

	describe("the menu of the file's name", () => {
		beforeEach(async () => {
			await host.open({ filePath: "src/theme.ts" });
		});

		it.each([
			["Copy Relative Path", "src/theme.ts"],
			["Copy Absolute Path", "/repo/src/theme.ts"],
		])("copies the conflicted file's path with %s", async (entry, copied) => {
			await host.chooseOn(pathButton(), entry);

			expect(host.clipboard.text).toBe(copied);
		});

		it("offers the paths and nothing else", async () => {
			await host.openMenuOn(pathButton());

			expect(host.contextMenu.groups()).toEqual([
				["Copy Relative Path", "Copy Absolute Path"],
			]);
		});

		it("opens under the name from the keyboard", async () => {
			onTestFinished(restoreLayout);
			stubLayout();
			setLayout(pathButton(), { left: 120, top: 60, width: 80, height: 20 });

			await click(pathButton(), { detail: 0 });

			expect(host.contextMenu.openedAt).toEqual({
				Logical: { x: 120, y: 80 },
			});
		});
	});
});
