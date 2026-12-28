import { describe, expect, it } from "vitest";
import {
	added,
	noNewlineMarker,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import type { DiffLine } from "../command-replies.js";
import { endingNotes } from "./ending-notes.js";

const QUIET = { invisibles: false };
const SHOWN = { invisibles: true };

describe(endingNotes, () => {
	it("notes both endings where a line's own ending changed", () => {
		const lines = [removed("x\n", 1), added("x\r\n", 1)];

		expect(Array.from(endingNotes(lines, QUIET))).toEqual([
			[0, "LF"],
			[1, "CRLF"],
		]);
	});

	it("notes a line with no newline after it, and gives git's marker none", () => {
		const lines = [removed("x", 1), noNewlineMarker(), added("x\n", 1)];

		expect(Array.from(endingNotes(lines, QUIET))).toEqual([
			[0, "No newline at end of file"],
		]);
	});

	it.each<{ what: string; lines: DiffLine[] }>([
		{
			what: "lines that end alike",
			lines: [removed("x\r\n", 1), added("y\r\n", 1)],
		},
		{ what: "an unchanged line", lines: [unchanged("x\r\n", 1)] },
		{
			what: "a line facing nothing",
			lines: [unchanged("x\n", 1), added("y\r\n", 2)],
		},
	])("leaves $what alone", ({ lines }) => {
		expect(endingNotes(lines, QUIET).size).toBe(0);
	});

	describe("while invisible characters are shown", () => {
		it("notes every CRLF, and leaves the ordinary ending alone", () => {
			const lines = [
				unchanged("a\r\n", 1),
				unchanged("b\n", 2),
				added("c\r\n", 3),
			];

			expect(Array.from(endingNotes(lines, SHOWN))).toEqual([
				[0, "CRLF"],
				[2, "CRLF"],
			]);
		});
	});
});
