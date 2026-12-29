import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	conflictRegion,
	gitMergedRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import {
	click,
	line,
	output,
	pane,
	scrollerOf,
} from "../../__tests__/helpers/merge/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge/merge-editor-host.js";
import { sidesOf } from "../../__tests__/helpers/merge/merge-sides.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { glyphsOver } from "../../__tests__/helpers/whitespace-glyphs.js";
import type { MergedSpan } from "../../lib/command-replies.js";
import { pathKey } from "../../lib/files/file-status.js";
import MergeEditor from "./MergeEditor.svelte";

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
});

describe(MergeEditor, () => {
	describe("when git merged a line only the incoming side changed", () => {
		beforeEach(async () => {
			host.holds(
				sidesOf(
					gitMergedRegion({
						ours: ["a", "b", "c", "d"],
						theirs: ["a", "theirs b", "c", "d"],
						merged: ["a", "theirs b", "c", "d"],
					}),
					conflictRegion(["ours e"], ["theirs e"]),
					mergedRegion(""),
				),
			);
			await host.open();
		});

		it("outputs the line as git merged it and leaves one conflict to resolve", () => {
			expect(output()).toHaveValue("a\ntheirs b\nc\nd\n");
			expect(screen.getByText("1 conflict left")).toBeVisible();
		});

		it("shows each side's own line in its pane beside the merged one", () => {
			expect(within(pane("current")).getByText("b")).toBeVisible();
			expect(within(pane("current")).queryByText("theirs b")).toBeNull();
			expect(within(pane("incoming")).getByText("theirs b")).toBeVisible();
		});
	});

	describe("the colors of each side's text", () => {
		const prefix = '\tconst shortcut = "🧭 Ctrl+';
		const ours = `${prefix}O";`;
		const theirs = `${prefix}K";`;
		const plain = { syntax_class: "", emphasized: false };
		const key = prefix.length;
		const spans: MergedSpan[] = [
			{ ...plain, start: 0, end: 1 },
			{ ...plain, start: 1, end: 6, syntax_class: "syn-keyword" },
			{ ...plain, start: 6, end: key },
			{
				start: key,
				end: key + 1,
				syntax_class: "syn-string",
				emphasized: true,
			},
			{ ...plain, start: key + 1, end: ours.length },
		];

		beforeEach(async () => {
			host.holds({
				...sidesOf(
					gitMergedRegion({
						ours: ["// current"],
						theirs: [],
						merged: ["// current"],
					}),
					conflictRegion([ours], [theirs]),
				),
				ours_spans: {
					1: [{ ...plain, start: 0, end: 10, syntax_class: "syn-comment" }],
					2: spans,
				},
				theirs_spans: { 1: spans },
			});
			await host.open();
		});

		it("come from the line of that side's own number", () => {
			const current = within(pane("current"));

			expect(current.getByText("// current")).toHaveClass("syn-comment");
			expect(current.getByText("const")).toHaveClass("syn-keyword");
			expect(within(pane("incoming")).getByText("const")).toHaveClass(
				"syn-keyword",
			);
		});

		it.each([
			{ side: "current", changed: "O", text: ours },
			{ side: "incoming", changed: "K", text: theirs },
		] as const)(
			"mark what changed on the $side side inside the exact line",
			({ side, changed, text }) => {
				const mark = within(pane(side)).getByRole("mark");

				expect(mark).toHaveClass("syn-string");
				expect(mark.textContent).toBe(changed);
				expect(mark.parentElement?.textContent).toBe(`${text}\t`);
			},
		);

		it("leave the line's own text out of what takes it", async () => {
			await fireEvent.click(within(pane("incoming")).getByRole("mark"));

			expect(line("Ctrl\\+K")).toHaveAttribute("aria-pressed", "false");
		});

		it("leave the taken line as it reads in the file", async () => {
			await click(line("Ctrl\\+K"));

			expect(output()).toHaveValue(`// current\n${theirs}`);
		});
	});

	it("draws nothing over a changed blank while invisibles are off", async () => {
		host.holds({
			...sidesOf(conflictRegion(["total"], ["total "])),
			theirs_spans: {
				1: [
					{ start: 0, end: 5, syntax_class: "", emphasized: false },
					{ start: 5, end: 6, syntax_class: "", emphasized: true },
				],
			},
		});

		await host.open();

		expect(glyphsOver(pane("incoming"))).toBe("");
	});

	it("says in the pane that hides nothing that the other one does", async () => {
		const shared = ["one", "two", "three"];
		host.holds({
			...sidesOf(
				gitMergedRegion({
					ours: ["added one", "added two", ...shared],
					theirs: shared,
					merged: ["added one", "added two", ...shared],
				}),
				conflictRegion(["ours"], ["theirs"]),
			),
			partners: { 0: [null, null, 0, 1, 2] },
		});
		await host.open();

		await press("Show conflicts with context");

		expect(
			within(pane("incoming")).getByRole("button", {
				name: "Expand hidden lines on the other side",
			}),
		).toBeVisible();
	});

	describe("showing the conflicts with only some context", () => {
		const first = ["one", "two", "three", "four", "five", "six"];
		const middle = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
		const choice = "\tnew value  ";

		beforeEach(async () => {
			host.holds({
				...sidesOf(
					gitMergedRegion({
						ours: first,
						theirs: first.slice(2),
						merged: first,
					}),
					conflictRegion([choice], ["incoming"]),
					mergedRegion(...middle),
					conflictRegion(["last ours"], ["last theirs"]),
				),
				partners: { 0: [null, null, 0, 1, 2, 3] },
			});
			await host.open();
			await press("Show conflicts with context");
		});

		it("hides the lines far from a conflict", () => {
			expect(within(pane("current")).queryByText("one")).toBeNull();
			expect(within(pane("incoming")).queryByText("three")).toBeNull();
			expect(within(pane("current")).queryByText("e")).toBeNull();
		});

		it("expands one gap on both sides and moves the focus to its first line", async () => {
			const incoming = within(pane("incoming"));
			const gap = incoming.getByRole("button", {
				name: "Expand 1 hidden line",
			});
			gap.focus();

			await click(gap);

			expect(incoming.getByText("three")).toBeVisible();
			expect(within(pane("current")).getByText("one")).toBeVisible();
			expect(within(pane("current")).queryByText("e")).toBeNull();
			expect(document.activeElement).toHaveTextContent(/^1\s*three$/);
		});

		it("hides an expanded gap again after the full file is shown", async () => {
			await press("Expand 1 hidden line");

			await press("Show full file");
			await press("Show conflicts with context");

			expect(within(pane("current")).queryByText("one")).toBeNull();
		});

		it("outputs the whole file and the exact line taken", async () => {
			await press("Show invisible characters");

			await press("7 new value");

			expect(
				screen.getByRole("button", { name: "7 new value" }),
			).toHaveAttribute("aria-pressed", "true");
			expect(output()).toHaveValue([...first, choice, ...middle].join("\n"));
		});

		it("draws an invisible character over the one it stands for", async () => {
			await press("Toggle word wrap");
			await press("Show invisible characters");

			const glyph = screen
				.getByRole("button", { name: "7 new value" })
				.closest("[data-conflict]")
				?.querySelector("[data-glyph='→']");

			expect(glyph?.textContent).toBe("\t");
		});
	});

	describe("panning a side across", () => {
		beforeEach(async () => {
			const long = "x".repeat(300);
			host.holdsFiles({
				"a.ts": sidesOf(mergedRegion("short", `${long}a`)),
				"b.ts": sidesOf(mergedRegion("short", `${long}b`)),
			});

			await host.open({ filePath: pathKey("a.ts") });

			scrollerOf("current").scrollLeft = 120;
			await fireEvent.scroll(scrollerOf("current"));
		});

		it("pans the other side with it", () => {
			expect(scrollerOf("incoming").scrollLeft).toBe(120);
		});

		it("opens another file at its left edge", async () => {
			await host.showFile("b.ts");

			expect(scrollerOf("current").scrollLeft).toBe(0);
			expect(scrollerOf("incoming").scrollLeft).toBe(0);
		});

		it("returns to where the file was panned", async () => {
			await host.showFile("b.ts");

			await host.showFile("a.ts");

			expect(scrollerOf("current").scrollLeft).toBe(120);
			expect(scrollerOf("incoming").scrollLeft).toBe(120);
		});
	});
});
