import { fireEvent } from "@testing-library/svelte";
import { tick } from "svelte";
import {
	assert,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
} from "vitest";
import { FakeIntersectionObserver } from "../../__tests__/helpers/fake-intersection-observer.js";
import {
	restoreLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { drawPageIn, isChosen } from "../../__tests__/helpers/page-fonts.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { revealFirstStretch } from "../../__tests__/helpers/revealed-text.js";
import {
	insetOf,
	ShownMergeOutput,
} from "../../__tests__/helpers/shown-merge-output.js";
import MergeOutput from "./MergeOutput.svelte";

describe(MergeOutput, () => {
	beforeEach(() => {
		RepositoryReadHost.untilTestEnds();
	});

	it.each([
		["with very many lines", "line\n".repeat(1000)],
		["with a great deal of text", "x".repeat(128 * 1024 + 1)],
	])("can be edited %s", async (_, text) => {
		const output = await ShownMergeOutput.show({ text });

		await fireEvent.input(output.area, { target: { value: `${text}!` } });

		expect(output.edits).toEqual([`${text}!`]);
		expect(output.area).not.toHaveAttribute("readonly");
	});

	it("lays its painted text at the area's inset, so the caret sits on the glyphs", async () => {
		const output = await ShownMergeOutput.show({ text: "a" });

		assert.isNotEmpty(insetOf(output.area));
		expect(insetOf(output.painted)).toEqual(insetOf(output.area));
	});

	describe("wrapping its lines", () => {
		it("keeps the selected text", async () => {
			const text = "first line\nsecond line";
			const output = await ShownMergeOutput.show({ text });
			output.area.setSelectionRange(2, 7, "backward");

			await output.given({ wordWrap: true });

			expect(output.area.wrap).toBe("soft");
			expect({
				value: output.area.value,
				start: output.area.selectionStart,
				end: output.area.selectionEnd,
				direction: output.area.selectionDirection,
			}).toEqual({ value: text, start: 2, end: 7, direction: "backward" });
		});

		it("wraps them again once the monospace font widens", async () => {
			onTestFinished(restoreLayout);
			stubLayout({
				width: 900,
				measure: (el) =>
					el.tagName === "SPAN" && isChosen("monospace")
						? { width: 1800 }
						: undefined,
			});
			const output = await ShownMergeOutput.show({
				text: "x".repeat(90),
				wordWrap: true,
				sources: ["ours"],
			});
			const heightBefore = output.lines[0].style.height;

			await drawPageIn({ monospace: "Wide" });

			expect(heightBefore).toBe("18px");
			expect(output.lines[0]).toHaveStyle({ height: "36px" });
		});
	});

	describe("showing whitespace", () => {
		it("marks each space and tab, and the trailing ones as such", async () => {
			const output = await ShownMergeOutput.show({ text: "a \tb \t\r\n" });

			await output.given({ showInvisibles: true });

			expect(output.glyphs).toEqual(["·", "→", "·", "→"]);
			expect(output.painted.querySelectorAll(".trailing-ws")).toHaveLength(2);
		});

		it("keeps the text it marks, out of reach of assistive tech", async () => {
			const output = await ShownMergeOutput.show({ text: "a \tb \t\r\n" });

			await output.given({ showInvisibles: true });

			expect(output.paintedText).toBe("a \tb \t\n");
			expect(output.painted).toHaveAttribute("aria-hidden", "true");
			expect(output.area).toHaveValue("a \tb \t\n");
		});

		describe("on a line far longer than the view", () => {
			const text = "a ".repeat(66_000);
			const props = { text, wordWrap: true, showInvisibles: true };

			it("marks the part in view", async () => {
				const output = await ShownMergeOutput.show(props);

				await revealFirstStretch(output.painted);

				expect(output.glyphs.length).toBeGreaterThan(0);
				expect(output.glyphs.length).toBeLessThan(text.length / 2);
				expect(output.painted.querySelector(".trailing-ws")).toBeNull();
				expect(output.paintedText).toBe(text);
			});

			it("lets go of the marks that scroll away", async () => {
				const output = await ShownMergeOutput.show(props);
				const stretch = await revealFirstStretch(output.painted);

				FakeIntersectionObserver.leave(stretch);
				await tick();

				expect(output.glyphs).toEqual([]);
				expect(output.area).toHaveValue(text);
			});
		});
	});

	describe("marking where the output came from", () => {
		it("paints each line in the color of the side it was taken from", async () => {
			const output = await ShownMergeOutput.show({
				text: "a\nb\nc",
				sources: [null, "ours", "theirs"],
			});

			expect(
				output.lines.map((line) => line.className.match(/from-\w+/)?.[0]),
			).toEqual([undefined, "from-current", "from-incoming"]);
		});

		it("draws a seam at the top of the line where a conflict with nothing taken sits", async () => {
			const output = await ShownMergeOutput.show({
				text: "a\nb",
				sources: [null, null],
				seams: [
					{ region: 10, line: 1 },
					{ region: 30, line: 2 },
				],
			});

			expect(output.seams).toEqual([
				{ region: 10, top: "18px" },
				{ region: 30, top: "36px" },
			]);
		});

		it("follows the lines a lone carriage return breaks off", async () => {
			const output = await ShownMergeOutput.show({
				text: "a\rb\nc",
				sources: [null, "ours"],
				seams: [{ region: 10, line: 1 }],
			});

			expect(
				output.lines.map((line) => line.getAttribute("data-source")),
			).toEqual([null, null, "ours"]);
			expect(output.seams).toEqual([{ region: 10, top: "36px" }]);
		});

		it("keeps the seams of an output too large to mark line by line", async () => {
			const output = await ShownMergeOutput.show({
				text: "line\n".repeat(1000),
				seams: [{ region: 10, line: 3 }],
			});

			expect(output.lines).toEqual([]);
			expect(output.seams).toEqual([{ region: 10, top: "54px" }]);
		});
	});
});
