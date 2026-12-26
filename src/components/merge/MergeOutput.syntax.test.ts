import { beforeEach, describe, expect, it } from "vitest";
import { TRAILING_SPACE } from "../../__tests__/helpers/diff-parts.js";
import { revealFirstStretch } from "../../__tests__/helpers/merge/revealed-text.js";
import {
	ShownMergeOutput,
	syntaxSpan,
} from "../../__tests__/helpers/merge/shown-merge-output.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { MergedSpan } from "../../lib/command-replies.js";
import MergeOutput from "./MergeOutput.svelte";

describe(MergeOutput, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	const highlighted = (lines: Record<number, readonly MergedSpan[]>) =>
		host.seedResponse("highlight_merge_output", lines);

	it("colors the text read with plain newlines", async () => {
		highlighted({
			1: [syntaxSpan("keyword", 0, 3)],
			3: [syntaxSpan("number", 0, 3)],
		});

		const output = await ShownMergeOutput.show({
			filePath: "theme.ts",
			text: "let\r\nbbb\r123",
		});

		expect(host.sent("highlight_merge_output")).toEqual([
			{ filePath: "theme.ts", text: "let\nbbb\n123" },
		]);
		expect(output.inSyntax("keyword")).toEqual(["let"]);
		expect(output.inSyntax("number")).toEqual(["123"]);
	});

	it("keeps the lines around an edit colored, on the same painted text", async () => {
		highlighted({
			1: [syntaxSpan("keyword", 0, 3)],
			3: [syntaxSpan("number", 0, 3)],
		});
		const output = await ShownMergeOutput.show({
			filePath: "theme.ts",
			text: "let\nbbb\n123",
		});
		const { painted } = output;

		await output.given({ text: "let\nnew line\nxxx\n123" });

		expect(output.inSyntax("keyword")).toEqual(["let"]);
		expect(output.inSyntax("number")).toEqual(["123"]);
		expect(output.paintedText).toBe("let\nnew line\nxxx\n123");
		expect(output.painted).toBe(painted);
	});

	describe("when the text is edited before its colors arrive", () => {
		const edited = "<tag> & 🧭";

		async function editedBeforeTheAnswer() {
			const first = host.holdNextReply("highlight_merge_output");
			highlighted({ 1: [syntaxSpan("string", 0, edited.length)] });
			const output = await ShownMergeOutput.show({
				filePath: "theme.ts",
				text: "old",
			});
			await output.given({ text: edited });
			first.release({ 1: [syntaxSpan("keyword", 0, 3)] });
			await repliesShown();

			return output;
		}

		it("drops the colors of the text it no longer holds", async () => {
			const output = await editedBeforeTheAnswer();

			expect(output.inSyntax("keyword")).toEqual([]);
			expect(output.paintedText).toBe(edited);
		});

		it("colors the edited text after a pause, as text and never as markup", async () => {
			const output = await editedBeforeTheAnswer();

			await output.pause();

			expect(output.inSyntax("string")).toEqual([edited]);
			expect(output.painted.querySelector("tag")).toBeNull();
			expect(output.area).toHaveValue(edited);
		});
	});

	it("asks once for a file whose grammar is not available", async () => {
		const output = await ShownMergeOutput.show({
			filePath: "notes.md",
			text: "first",
		});
		await output.given({ text: "first edit" });

		await output.pause();

		expect(host.count("highlight_merge_output")).toBe(1);
		expect(output.area).toHaveValue("first edit");
	});

	it.each([
		["with very many lines", "line\n".repeat(1000)],
		["with a great deal of text", "x".repeat(128 * 1024 + 1)],
	])("asks for no colors for an output %s", async (_, text) => {
		await ShownMergeOutput.show({ filePath: "theme.ts", text });

		expect(host.count("highlight_merge_output")).toBe(0);
	});

	it("colors the text in view beside its whitespace marks", async () => {
		const line = "a \t".repeat(50);
		const text = new Array<string>(600).fill(line).join("\n");
		highlighted({
			1: [syntaxSpan("comment", 0, 3), syntaxSpan("string", 3, line.length)],
		});
		const output = await ShownMergeOutput.show({
			filePath: "theme.ts",
			text,
			showInvisibles: true,
		});

		await revealFirstStretch(output.painted);

		expect(output.inSyntax("comment")).toEqual(["a \t"]);
		expect(output.inSyntax("string")).toEqual([line.slice(3)]);
		expect(output.glyphs).toHaveLength(100);
		expect(output.painted.querySelectorAll(TRAILING_SPACE)).toHaveLength(2);
		expect(output.paintedText).toBe(text);
	});
});
