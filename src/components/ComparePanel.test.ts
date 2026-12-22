import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub.js";
import type { CommitDetail, FileDiff } from "../lib/command-replies.js";
import { exactLabel } from "../lib/relative-time.js";
import { SHOW_DELAY_MS } from "../lib/tooltip.js";
import ComparePanel from "./ComparePanel.svelte";

import "../__tests__/helpers/tauri-mock";

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

function detail(oid: string, summary: string): CommitDetail {
	return {
		oid: oid.repeat(5).slice(0, 40),
		short_oid: oid.slice(0, 7),
		summary,
		body: null,
		message: summary,
		author_name: "Test User",
		author_email: "test@test.com",
		author_timestamp: 1700000000,
		committer_name: "Test User",
		committer_email: "test@test.com",
		committer_timestamp: 1700000000,
		parent_oids: [],
		is_stash: false,
	};
}

const base = detail("aaaa111a", "base commit");
const target = detail("bbbb222b", "target commit");

const fileDiffs: FileDiff[] = [
	{
		path: "src/main.ts",
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
	},
];

const stat = { insertions: 48, deletions: 102, files_changed: 3 };

function renderPanel(overrides: Record<string, unknown> = {}) {
	const onswap = vi.fn();
	const onclose = vi.fn();
	const onfileselect = vi.fn();
	const { rerender } = render(ComparePanel, {
		props: {
			base,
			target,
			fileDiffs,
			stat,
			selectedFile: null,
			onfileselect,
			onswap,
			onclose,
			...overrides,
		},
	});
	return { onswap, onclose, onfileselect, rerender };
}

describe("ComparePanel", () => {
	it("shows both short OIDs in Base → Target order", () => {
		renderPanel();
		const header = screen.getByTestId("compare-header");
		const text = header.textContent ?? "";
		expect(text).toContain("aaaa111");
		expect(text).toContain("bbbb222");
		expect(text.indexOf("aaaa111")).toBeLessThan(text.indexOf("bbbb222"));
	});

	it("swaps direction through the swap button", async () => {
		const { onswap } = renderPanel();
		await fireEvent.click(
			screen.getByRole("button", { name: "Swap comparison direction" }),
		);
		expect(onswap).toHaveBeenCalledOnce();
	});

	it("labels an empty-tree Base and disables the swap", () => {
		renderPanel({ base: null });
		expect(screen.getByTestId("compare-header").textContent).toContain(
			"empty tree",
		);
		const swap = screen.getByRole("button", {
			name: "Swap comparison direction",
		});
		expect(swap).toBeDisabled();
	});

	it("draws the swap and the close as small ghost icon controls", () => {
		renderPanel();

		for (const name of ["Swap comparison direction", "Close comparison"]) {
			expect(screen.getByRole("button", { name })).toHaveClass(
				"w-control-sm",
				"bg-transparent",
			);
		}
	});

	it("sets each SHA in a plain badge", () => {
		renderPanel();

		for (const sha of screen.getAllByTitle("Copy SHA")) {
			expect(sha).toHaveClass(
				"bg-surface-chip",
				"font-mono",
				"font-medium",
				"text-text",
			);
		}
		expect(screen.getAllByTitle("Copy SHA")).toHaveLength(2);
	});

	it("copies a side's full oid from its SHA", async () => {
		vi.mocked(writeText).mockClear();
		renderPanel();

		await fireEvent.click(screen.getByText("aaaa111"));

		expect(vi.mocked(writeText)).toHaveBeenCalledWith(base.oid);
	});

	it("selects a file from the list", async () => {
		const { onfileselect } = renderPanel();
		await fireEvent.click(screen.getByTitle("src/main.ts"));
		expect(onfileselect).toHaveBeenCalledWith("src/main.ts");
	});

	it("highlights a fuzzy path across its folder and filename", async () => {
		stubLayout({ width: 300, height: 4000 });
		onTestFinished(restoreLayout);
		renderPanel({
			treeViewEnabled: true,
			fileDiffs: [{ ...fileDiffs[0], path: "scripts/drive/native.ts" }],
		});
		expect(screen.getByText("scripts/drive")).toHaveClass("font-medium");
		await fireEvent.click(screen.getByRole("button", { name: "Filter files" }));
		const filter = screen.getByRole("textbox", { name: "Filter files" });
		await fireEvent.input(filter, { target: { value: "dnv" } });

		const folder = screen.getByRole("treeitem", { expanded: true });
		const filename = screen.getByTitle("scripts/drive/native.ts");
		expect(folder.querySelector("mark")).toHaveTextContent(/^d$/);
		expect(
			Array.from(filename.querySelectorAll("mark"), (mark) => mark.textContent),
		).toEqual(["n", "v"]);

		await fireEvent.input(filter, { target: { value: "native" } });
		expect(screen.getByText("scripts/drive")).not.toHaveClass("font-medium");
	});

	it("filters renamed paths without opening a diff and restores the tree on Escape", async () => {
		stubLayout({ width: 300, height: 4000 });
		onTestFinished(restoreLayout);
		const { onfileselect } = renderPanel({
			treeViewEnabled: true,
			selectedFile: "src/main.ts",
			fileDiffs: [
				...fileDiffs,
				{
					...fileDiffs[0],
					path: "lib/new.ts",
					old_path: "old/Foo.ts",
					status: "Renamed",
				},
			],
		});

		const tree = screen.getByRole("tree");
		await fireEvent.click(screen.getByRole("treeitem", { name: /^lib/ }));
		expect(screen.getByTitle("src/main.ts")).toBeVisible();
		tree.focus();
		await fireEvent.keyDown(tree, { key: "/" });
		const filter = screen.getByRole("textbox", { name: "Filter files" });
		expect(filter).toHaveFocus();
		await fireEvent.input(filter, { target: { value: "old/foo" } });
		expect(screen.getByText("1 of 2 files changed")).toBeVisible();
		const rename = screen.getByTitle("old/Foo.ts → lib/new.ts");
		expect(rename).toBeVisible();
		expect(
			Array.from(rename.querySelectorAll("mark"), (mark) => mark.textContent),
		).toEqual(["Foo", "old/"]);
		expect(screen.queryByTitle("src/main.ts")).toBeNull();
		expect(onfileselect).not.toHaveBeenCalled();

		const bulk = screen.getByRole("button", {
			name: "Collapse all directories",
		});
		await fireEvent.click(bulk);
		expect(screen.queryByTitle("old/Foo.ts → lib/new.ts")).toBeNull();
		expect(screen.getByText("1 of 2 files changed")).toBeVisible();
		await fireEvent.click(bulk);
		expect(screen.getByTitle("old/Foo.ts → lib/new.ts")).toBeVisible();

		await fireEvent.click(bulk);
		await fireEvent.input(filter, { target: { value: "main" } });
		expect(screen.getByTitle("src/main.ts")).toBeVisible();

		bulk.focus();
		await fireEvent.keyDown(bulk, { key: "Escape" });
		expect(tree).toHaveFocus();
		expect(screen.getByText("2 files changed")).toBeVisible();
		expect(screen.getByTitle("src/main.ts")).toBeVisible();
		expect(screen.queryByTitle("old/Foo.ts → lib/new.ts")).toBeNull();
		expect(onfileselect).not.toHaveBeenCalled();
	});

	it("reopens the matching folders on switching to tree view with a filter active", async () => {
		stubLayout({ width: 300, height: 4000 });
		onTestFinished(restoreLayout);
		const { rerender } = renderPanel({
			treeViewEnabled: true,
			fileDiffs: [...fileDiffs, { ...fileDiffs[0], path: "docs/guide.md" }],
		});
		await fireEvent.click(screen.getByRole("button", { name: "Filter files" }));
		const filter = screen.getByRole("textbox", { name: "Filter files" });
		await fireEvent.input(filter, { target: { value: "main" } });
		await fireEvent.click(
			screen.getByRole("button", { name: "Collapse all directories" }),
		);
		expect(screen.queryByTitle("src/main.ts")).toBeNull();

		await rerender({ treeViewEnabled: false });
		await rerender({ treeViewEnabled: true });

		expect(screen.getByTitle("src/main.ts")).toBeVisible();
		expect(screen.queryByTitle("docs/guide.md")).toBeNull();
		await fireEvent.keyDown(filter, { key: "Escape" });
		expect(screen.getByTitle("docs/guide.md")).toBeVisible();
	});

	it("returns focus to the filter trigger when the directory action becomes disabled", async () => {
		stubLayout({ width: 300, height: 4000 });
		onTestFinished(restoreLayout);
		const { rerender } = renderPanel({ treeViewEnabled: true });
		const bulk = screen.getByRole("button", {
			name: "Collapse all directories",
		});

		bulk.focus();
		await fireEvent.keyDown(bulk, { key: "/" });
		const filter = screen.getByRole("textbox", { name: "Filter files" });
		expect(filter).toHaveFocus();
		await rerender({ fileDiffs: [{ ...fileDiffs[0], path: "README.md" }] });
		expect(bulk).toBeDisabled();

		await fireEvent.keyDown(filter, { key: "Escape" });
		expect(screen.getByRole("button", { name: "Filter files" })).toHaveFocus();
		expect(screen.getByTitle("README.md")).toBeVisible();
	});

	it("closes through the close button", async () => {
		const { onclose } = renderPanel();
		await fireEvent.click(
			screen.getByRole("button", { name: "Close comparison" }),
		);
		expect(onclose).toHaveBeenCalledOnce();
	});

	it("shows each commit's author and age on its card", () => {
		renderPanel();
		expect(screen.getAllByText("Test User")).toHaveLength(2);
		expect(screen.getAllByText(/ago$/)).toHaveLength(2);
	});

	it("reveals the exact date on hover, and carries it as the accessible name", () => {
		vi.useFakeTimers();
		try {
			renderPanel();
			const exact = exactLabel(base.author_timestamp);
			const cell = screen.getAllByText(/ago$/)[0];

			expect(cell.getAttribute("title")).toBeNull();
			expect(cell.getAttribute("aria-label")).toBe(exact);

			cell.dispatchEvent(new MouseEvent("mouseenter"));
			vi.advanceTimersByTime(SHOW_DELAY_MS);

			expect(document.querySelector(".tooltip-pop")?.textContent).toBe(exact);
		} finally {
			document.querySelector(".tooltip-pop")?.remove();
			vi.useRealTimers();
		}
	});

	it("counts files from the list and totals lines from the stat", () => {
		// files_changed: 3 collapses renames the file list splits into two
		// entries \u2014 the count must agree with the list the user sees below it.
		renderPanel();
		expect(screen.getByText("1 file changed")).toBeInTheDocument();
		expect(screen.getByText("+48")).toBeInTheDocument();
		expect(screen.getByText("\u2212102")).toBeInTheDocument();
	});

	it("counts from the file list and holds the totals while they load", () => {
		renderPanel({ stat: null });
		expect(screen.getByText("1 file changed")).toBeInTheDocument();
		expect(screen.queryByText("+48")).toBeNull();
	});
});
