import {
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import DiffPanel from "../../__tests__/helpers/controlled-diff-panel.svelte";
import {
	clampScrollTop,
	viewportOf,
} from "../../__tests__/helpers/diff-lines.js";
import {
	navDiff,
	secondHunkTop,
} from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	diffProps,
	flushPrefs,
	showDiff,
} from "../../__tests__/helpers/shown-diff.js";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import type { FileDiff, Thread } from "../../lib/command-replies.js";
import { FIXED_ROW_HEIGHTS } from "../../lib/diff/diff-row-heights.js";
import { pathKey } from "../../lib/files/file-status.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe("DiffPanel hunk navigation", () => {
	function renderNav(viewComments: readonly Thread[] = [], keysActive = true) {
		const result = render(DiffPanel, {
			props: diffProps({
				fileDiffs: [navDiff],
				diffKind: "unstaged",
				repoPath: "/repo",
				selectedPath: pathKey("src/main.ts"),
				viewComments,
				keysActive,
			}),
		});
		return { ...result, ready: flushPrefs() };
	}

	const overlappingAnchor = {
		commit_oid: "abc123",
		file_path: "src/main.ts",
		source: "Diff",
		side: "New",
		start_line: 1,
		end_line: 2,
	} as const;

	it("shows overlapping threads together and folds each independently", async () => {
		const first = aThread({
			id: aThreadId("range-one"),
			anchor: { ...overlappingAnchor, side: "Old" },
			text: "First range note",
		});
		const second = aThread({
			id: aThreadId("range-two"),
			anchor: overlappingAnchor,
			text: "Second range note",
		});
		const { ready } = renderNav([first, second]);
		await ready;

		const before = await screen.findByRole("article", {
			name: "Comment on before lines 1–2",
		});
		const after = await screen.findByRole("article", {
			name: "Comment on lines 1–2",
		});
		expect(
			within(before).getByText("Comment on before lines 1–2"),
		).toBeVisible();
		expect(within(after).getByText("Comment on lines 1–2")).toBeVisible();
		expect(within(before).getByText("First range note")).toBeVisible();
		expect(within(after).getByText("Second range note")).toBeVisible();

		await fireEvent.click(
			within(before).getByRole("button", { name: "Collapse thread" }),
		);

		expect(
			within(before).getByText("Comment on before lines 1–2"),
		).toBeVisible();
		expect(
			within(before).getByRole("button", { name: "Expand thread" }),
		).toBeVisible();
		expect(within(after).getByText("Second range note")).toBeVisible();
		expect(
			within(before).queryByRole("textbox", { name: "Reply" }),
		).not.toBeInTheDocument();
		expect(within(after).getByRole("textbox", { name: "Reply" })).toBeVisible();
	});

	it("jumps to the first line and opens the requested overlapping thread", async () => {
		const before = aThread({
			id: aThreadId("range-one"),
			state: "done",
			anchor: { ...overlappingAnchor, side: "Old" },
		});
		const after = aThread({
			id: aThreadId("range-two"),
			state: "done",
			anchor: overlappingAnchor,
		});
		const { container, component, ready } = renderNav([before, after]);
		await ready;

		component.jumpToThread(after, 1, "New");
		await tick();

		await waitFor(() =>
			expect(viewportOf(container).scrollTop).toBe(
				FIXED_ROW_HEIGHTS.hunkHeader,
			),
		);
		expect(
			within(
				screen.getByRole("article", { name: "Comment on lines 1–2" }),
			).getByRole("button", { name: "Collapse thread" }),
		).toBeVisible();
		expect(
			within(
				screen.getByRole("article", { name: "Comment on before lines 1–2" }),
			).getByRole("button", { name: "Expand thread" }),
		).toBeVisible();
	});

	it("steps through hunks with the toolbar and reports the destination", async () => {
		const { container, ready } = renderNav();
		await ready;
		const next = screen.getByRole("button", { name: "Next hunk" });

		await fireEvent.click(next);

		expect(viewportOf(container).scrollTop).toBe(secondHunkTop);
		expect(screen.getByRole("status", { name: "Hunk" })).toHaveTextContent(
			"2 / 2",
		);
		expect(next).toHaveAttribute("aria-disabled", "true");
	});

	it("follows a manual scroll when stepping back with the toolbar", async () => {
		const { container, ready } = renderNav();
		await ready;
		const viewport = viewportOf(container);
		viewport.scrollTop = secondHunkTop;
		await fireEvent.scroll(viewport);
		const previous = screen.getByRole("button", { name: "Previous hunk" });
		const position = screen.getByRole("status", { name: "Hunk" });
		expect(position).toHaveTextContent("2 / 2");

		await fireEvent.click(previous);

		expect(viewport.scrollTop).toBe(0);
		expect(position).toHaveTextContent("1 / 2");
		expect(previous).toHaveAttribute("aria-disabled", "true");
	});

	it("scrolls the list to the next hunk's row on ]", async () => {
		const { container, ready } = renderNav();
		await ready;

		await fireEvent.keyDown(window, { key: "]" });
		await tick();

		expect(viewportOf(container).scrollTop).toBe(secondHunkTop);
	});

	// Split view is virtualized too, and publishes the same handle: both of hunk
	// 0's lines are Context, so they pair one-to-one and the second hunk's header
	// lands at the same offset as in the inline view.
	it("scrolls the split list to the next hunk's row on ]", async () => {
		host.preferences.set("diff_layout_mode", "split");
		const { container, ready } = renderNav();
		await ready;

		await fireEvent.keyDown(window, { key: "]" });
		await tick();

		expect(viewportOf(container).scrollTop).toBe(secondHunkTop);
		expect(screen.getByRole("status", { name: "Hunk" })).toHaveTextContent(
			"2 / 2",
		);
		expect(
			screen.getByText("@@ -10,3 +10,2 @@").closest(".hunk-toolbar")?.className,
		).toContain("hunk-highlight");
	});

	it.each([
		{ name: "Cmd+]", key: "]", metaKey: true },
		{ name: "Ctrl+]", key: "]", ctrlKey: true },
		{ name: "Alt+]", key: "]", altKey: true },
	])("stays put on $name", async ({ name: _, ...init }) => {
		const { container, ready } = renderNav();
		await ready;

		await fireEvent.keyDown(window, init);
		await tick();

		expect(viewportOf(container).scrollTop).toBe(0);
	});

	it("stays put on ] while its tab is hidden", async () => {
		const { container, ready } = renderNav([], false);
		await ready;

		await fireEvent.keyDown(window, { key: "]" });
		await tick();

		expect(viewportOf(container).scrollTop).toBe(0);
	});

	it("scrolls back to the previous hunk's row on [", async () => {
		const { container, ready } = renderNav();
		await ready;

		await fireEvent.keyDown(window, { key: "]" });
		await tick();
		await fireEvent.keyDown(window, { key: "[" });
		await tick();

		expect(viewportOf(container).scrollTop).toBe(0);
	});

	it("stays put on ] once the last hunk is focused", async () => {
		const { container, ready } = renderNav();
		await ready;

		await fireEvent.keyDown(window, { key: "]" });
		await tick();
		await fireEvent.keyDown(window, { key: "]" });
		await tick();

		expect(viewportOf(container).scrollTop).toBe(secondHunkTop);
	});

	// The reader's own scrolling moves where the next and previous hunks are,
	// so a step goes from what is on screen, not from the last hunk stepped to.
	it("scrolls back to the hunk above on [ after the reader scrolled past it", async () => {
		const { container, ready } = renderNav();
		await ready;
		const viewport = viewportOf(container);

		viewport.scrollTop = secondHunkTop + FIXED_ROW_HEIGHTS.hunkHeader + 1;
		await fireEvent.scroll(viewport);
		await fireEvent.keyDown(window, { key: "[" });
		await tick();

		expect(viewport.scrollTop).toBe(secondHunkTop);
	});

	it("scrolls to the hunk below on ] after the reader scrolled back above it", async () => {
		const { container, ready } = renderNav();
		await ready;
		const viewport = viewportOf(container);

		await fireEvent.keyDown(window, { key: "]" });
		await tick();
		viewport.scrollTop = 0;
		await fireEvent.scroll(viewport);
		await fireEvent.keyDown(window, { key: "]" });
		await tick();

		expect(viewport.scrollTop).toBe(secondHunkTop);
	});

	it("steps from the source viewport after it scrolls away and back to a clamped jump", async () => {
		vi.useFakeTimers();
		onTestFinished(() => {
			vi.useRealTimers();
		});
		stubLayout({ width: 900, height: 116, replace: true });
		const { container, ready } = renderNav();
		await ready;
		const viewport = viewportOf(container);
		const content = viewport.querySelector<HTMLElement>(
			".exact-virtual-content",
		);
		const lastHeader = screen
			.getByText("@@ -10,3 +10,2 @@")
			.closest(".hunk-toolbar");
		const contentHeight = Number.parseFloat(content?.style.height ?? "");
		clampScrollTop(viewport, contentHeight);
		const bottom = contentHeight - viewport.clientHeight;
		expect(bottom).toBeGreaterThan(0);
		expect(bottom).toBeLessThan(secondHunkTop);

		await fireEvent.keyDown(window, { key: "]" });
		await fireEvent.scroll(viewport);
		expect(viewport.scrollTop).toBe(bottom);
		expect(screen.getByRole("status", { name: "Hunk" })).toHaveTextContent(
			"2 / 2",
		);
		expect(lastHeader).toHaveClass("hunk-highlight");
		vi.advanceTimersByTime(600);
		await tick();
		expect(lastHeader).not.toHaveClass("hunk-highlight");
		await fireEvent.scroll(viewport, { target: { scrollTop: bottom - 1 } });
		await fireEvent.scroll(viewport, { target: { scrollTop: bottom } });

		await fireEvent.keyDown(window, { key: "]" });

		expect(lastHeader).toHaveClass("hunk-highlight");
	});

	// A refetch moves the hunks under a scroll position the reader left alone,
	// so the step goes from the rows now on screen. Two more lines in the first
	// hunk move the second header down by two rows.
	it("scrolls to the hunk below on ] after a refetch moved the hunks", async () => {
		const { container, ready, rerender } = renderNav();
		await ready;
		const [first, second] = navDiff.hunks;
		const context = (content: string, lineno: number) => ({
			origin: "Context" as const,
			content,
			old_lineno: lineno,
			new_lineno: lineno,
			spans: [],
			pairing: { kind: "unknown" as const },
		});
		const refetched: FileDiff = {
			...navDiff,
			hunks: [
				{
					...first,
					header: "@@ -1,4 +1,4 @@",
					old_lines: 4,
					new_lines: 4,
					lines: [...first.lines, context("beta 2", 3), context("beta 3", 4)],
				},
				second,
			],
		};

		await fireEvent.keyDown(window, { key: "]" });
		await tick();
		await rerender({ fileDiffs: [refetched] });
		await fireEvent.keyDown(window, { key: "]" });
		await tick();

		expect(viewportOf(container).scrollTop).toBe(secondHunkTop + 2 * 18);
	});

	// A file shown whole arrives as one hunk, so the steps are its runs of
	// changed lines: here delta and epsilon, the fourth and fifth rows.
	describe("with the whole file shown", () => {
		async function renderWhole(layout: "inline" | "split") {
			host.preferences.set("diff_layout_mode", layout);
			const result = await showDiff({
				fileDiffs: [navDiff],
				diffKind: "unstaged",
				contentMode: "full",
				repoPath: "/repo",
				selectedPath: pathKey("src/main.ts"),
				keysActive: true,
			});
			return result;
		}

		it.each(["inline", "split"] as const)(
			"reaches a lone change in the %s view from the toolbar",
			async (layout) => {
				const { container } = await renderWhole(layout);
				const position = screen.getByRole("status", { name: "Change" });
				expect(position).toHaveTextContent("0 / 1");

				await fireEvent.click(
					screen.getByRole("button", { name: "Next change" }),
				);

				expect(viewportOf(container).scrollTop).toBe(3 * 18);
				expect(position).toHaveTextContent("1 / 1");
			},
		);

		it.each(["inline", "split"] as const)(
			"scrolls the %s view to the next run of changed lines on ]",
			async (layout) => {
				const { container } = await renderWhole(layout);

				await fireEvent.keyDown(window, { key: "]" });
				await tick();

				expect(viewportOf(container).scrollTop).toBe(3 * 18);
			},
		);

		it.each(["inline", "split"] as const)(
			"flashes the %s view's run of changed lines on ] and clears it when the flash ends",
			async (layout) => {
				const { container } = await renderWhole(layout);
				vi.useFakeTimers();
				try {
					await fireEvent.keyDown(window, { key: "]" });
					await tick();

					const lit = [...container.querySelectorAll(".run-flash")].map(
						(row) => row.textContent ?? "",
					);
					expect(lit.join(" ")).toMatch(/delta[\s\S]*epsilon/);
					expect(lit.join(" ")).not.toContain("gamma");

					vi.advanceTimersByTime(600);
					await tick();

					expect(container.querySelectorAll(".run-flash")).toHaveLength(0);
				} finally {
					vi.useRealTimers();
				}
			},
		);

		it("scrolls the inline view to the anchored line's own row", async () => {
			const { container, component } = await renderWhole("inline");

			component.scrollToLine(11, "New");
			await tick();

			expect(viewportOf(container).scrollTop).toBe(4 * 18);
		});
	});

	it("scrolls to the anchored new-side line's own row, not to its hunk header", async () => {
		const { container, component, ready } = renderNav();
		await ready;

		component.scrollToLine(11, "New");
		await tick();

		expect(viewportOf(container).scrollTop).toBe(
			secondHunkTop + FIXED_ROW_HEIGHTS.hunkHeader + 2 * 18,
		);
	});

	it("resolves an old-side anchor against the old line numbers", async () => {
		const { container, component, ready } = renderNav();
		await ready;

		component.scrollToLine(11, "Old");
		await tick();

		expect(viewportOf(container).scrollTop).toBe(
			secondHunkTop + FIXED_ROW_HEIGHTS.hunkHeader + 18,
		);
	});

	it("falls back to the hunk's own row for a line number the hunk does not carry", async () => {
		const { container, component, ready } = renderNav();
		await ready;

		component.scrollToLine(12, "Old");
		await tick();

		expect(viewportOf(container).scrollTop).toBe(secondHunkTop);
	});

	it("scrolls to a thread drawn between the hunks when no hunk covers its line", async () => {
		const between = aThread({
			id: aThreadId("t-between"),
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "Diff",
				side: "New",
				start_line: 5,
				end_line: 5,
			},
		});
		const { container, component, ready } = renderNav([between]);
		await ready;

		component.scrollToLine(5, "New");
		await tick();
		await tick();

		expect(viewportOf(container).scrollTop).toBe(secondHunkTop);
	});

	it("scrolls the split list to a thread drawn between the hunks", async () => {
		host.preferences.set("diff_layout_mode", "split");
		const between = aThread({
			id: aThreadId("t-between"),
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "Diff",
				side: "Old",
				start_line: 5,
				end_line: 5,
			},
		});
		const { container, component, ready } = renderNav([between]);
		await ready;

		component.scrollToLine(5, "Old");
		await tick();
		await tick();

		expect(viewportOf(container).scrollTop).toBe(secondHunkTop);
	});

	it("falls back to the first hunk when no hunk covers the line", async () => {
		const { container, component, ready } = renderNav();
		await ready;

		await fireEvent.keyDown(window, { key: "]" });
		await tick();
		component.scrollToLine(900, "New");
		await tick();

		expect(viewportOf(container).scrollTop).toBe(0);
	});

	it("flashes the target hunk's header row and clears it when the flash ends", async () => {
		const { ready } = renderNav();
		await ready;

		vi.useFakeTimers();
		try {
			await fireEvent.keyDown(window, { key: "]" });
			await tick();

			const toolbar = screen
				.getByText("@@ -10,3 +10,2 @@")
				.closest(".hunk-toolbar");
			expect(toolbar?.className).toContain("hunk-highlight");

			vi.advanceTimersByTime(600);
			await tick();

			expect(
				screen.getByText("@@ -10,3 +10,2 @@").closest(".hunk-toolbar")
					?.className,
			).not.toContain("hunk-highlight");
		} finally {
			vi.useRealTimers();
		}
	});

	describe("when a jump lands on a done thread", () => {
		const done = aThread({
			id: aThreadId("t-done"),
			state: "done",
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "Diff",
				side: "New",
				start_line: 11,
				end_line: 11,
			},
		});

		async function renderJumpTarget(props: {
			layout: "inline" | "split";
			contentMode: "hunk" | "full";
			fileDiff: FileDiff;
		}) {
			host.preferences.set("diff_layout_mode", props.layout);
			const result = await showDiff({
				fileDiffs: [props.fileDiff],
				diffKind: "unstaged",
				contentMode: props.contentMode,
				repoPath: "/repo",
				selectedPath: pathKey("src/main.ts"),
				viewComments: [done],
			});
			return result;
		}

		it.each([
			{ layout: "inline", contentMode: "hunk" },
			{ layout: "split", contentMode: "hunk" },
			{ layout: "inline", contentMode: "full" },
			{ layout: "split", contentMode: "full" },
		] as const)(
			"opens it in the $layout layout in $contentMode mode",
			async ({ layout, contentMode }) => {
				const { component } = await renderJumpTarget({
					layout,
					contentMode,
					fileDiff: navDiff,
				});

				component.jumpToThread(done, 11, "New");
				await tick();

				expect(
					screen.getByRole("button", { name: "Collapse thread" }),
				).toHaveAttribute("aria-expanded", "true");
			},
		);

		it("keeps it open through a switch to the side-by-side view", async () => {
			const { component, container } = await renderJumpTarget({
				layout: "inline",
				contentMode: "hunk",
				fileDiff: navDiff,
			});
			component.jumpToThread(done, 11, "New");
			await tick();

			await fireEvent.click(screen.getByTitle("Side-by-side view"));
			await flushPrefs();

			expect(container.querySelectorAll(".split-row")).not.toHaveLength(0);
			expect(
				screen.getByRole("button", { name: "Collapse thread" }),
			).toHaveAttribute("aria-expanded", "true");
		});

		it("opens it under the note of a file with no changes", async () => {
			const { component } = await renderJumpTarget({
				layout: "inline",
				contentMode: "hunk",
				fileDiff: { ...navDiff, hunks: [] },
			});

			component.jumpToThread(done, 11, "New");
			await tick();

			expect(
				screen.getByRole("button", { name: "Collapse thread" }),
			).toHaveAttribute("aria-expanded", "true");
		});
	});
});
