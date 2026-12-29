import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeMergeSides } from "../../__tests__/helpers/factories.js";
import {
	onceChosen,
	wideLetterW,
} from "../../__tests__/helpers/font-layout.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { setLayout, stubLayout } from "../../__tests__/helpers/layout-stub.js";
import {
	click,
	pane,
	pathActions,
} from "../../__tests__/helpers/merge/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge/merge-editor-host.js";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { pathKey } from "../../lib/files/file-status.js";
import MergeEditor from "./MergeEditor.svelte";

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
});

describe(MergeEditor, () => {
	it("says it is loading until the file's sides arrive", async () => {
		host.holdNextReply("get_merge_sides");

		await host.open();

		expect(screen.getByText("Loading merge editor…")).toBeVisible();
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
	])("paints %s with %s once it can be pressed", async (name, tone) => {
		await host.open();
		await press("Take All Current");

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

	it("says under the pointer which side git calls ours", async () => {
		host.holds({ ...makeMergeSides(), current_label: "main" });

		await host.open();

		const heading = within(pane("current")).getByText("Current", {
			selector: "[data-tooltip]",
		});
		expect(tooltipOver(heading)).toBe("Current (Ours)");
	});

	it("names the keys that step between conflicts and save", async () => {
		await host.open();

		const legend = screen.getByRole("list", { name: "Keyboard shortcuts" });
		expect(within(legend).getByText("Previous / Next Conflict")).toBeVisible();
		expect(within(legend).getByText("Save and Mark Resolved")).toBeVisible();
	});

	it("disables word wrap once the font chosen is not fixed-pitch", async () => {
		stubLayout({
			width: 900,
			height: 400,
			measure: onceChosen("monospace", wideLetterW(1200)),
		});
		await host.open();
		const wrap = screen.getByRole("button", { name: "Toggle word wrap" });
		expect(wrap).toBeEnabled();

		await drawPageIn({ monospace: "Proportional" });

		expect(wrap).toBeDisabled();
		expect(wrap).toHaveAccessibleDescription(
			"Word wrap needs a fixed-pitch diff font",
		);
	});

	describe("the menu of the file's name", () => {
		beforeEach(async () => {
			await host.open({ filePath: pathKey("src/theme.ts") });
		});

		it.each([
			["Copy Relative Path", "src/theme.ts"],
			["Copy Absolute Path", "/repo/src/theme.ts"],
		])("copies the conflicted file's path with %s", async (entry, copied) => {
			await host.chooseOn(pathActions(), entry);

			expect(host.clipboard.text).toBe(copied);
		});

		it("offers the paths and nothing else", async () => {
			await host.openMenuOn(pathActions());

			expect(host.contextMenu.groups()).toEqual([
				["Copy Relative Path", "Copy Absolute Path"],
			]);
		});

		it("opens under the name from the keyboard", async () => {
			stubLayout();
			setLayout(pathActions(), { left: 120, top: 60, width: 80, height: 20 });

			await click(pathActions(), { detail: 0 });

			expect(host.contextMenu.openedAt).toEqual({
				Logical: { x: 120, y: 80 },
			});
		});
	});
});
