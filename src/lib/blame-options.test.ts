import { describe, expect, it } from "vitest";
import {
	detectionEntries,
	PLAIN_DETECTION,
	storedDetections,
} from "./blame-options.js";

describe("storedDetections", () => {
	it("reads what each repository looks past", () => {
		const copies = { ignoreWhitespace: true, moves: false, copies: true };
		const stored = {
			"/a": { detection: copies },
			"/b": { detection: PLAIN_DETECTION },
		};

		expect(storedDetections(stored)).toEqual({
			"/a": copies,
			"/b": PLAIN_DETECTION,
		});
	});

	it("reads past the ignore lists an older version kept", () => {
		const stored = {
			"/a": {
				ignoreLists: { configured: false, root: false },
				detection: { ...PLAIN_DETECTION, moves: true },
			},
		};

		expect(storedDetections(stored)).toEqual({
			"/a": { ...PLAIN_DETECTION, moves: true },
		});
	});

	it("gives a choice the store holds no answer for its default", () => {
		const stored = { "/a": { detection: { moves: true, copies: "no" } } };

		expect(storedDetections(stored)).toEqual({
			"/a": { ...PLAIN_DETECTION, moves: true },
		});
	});

	it("leaves out a repository whose options are no record", () => {
		const stored = { "/a": "off", "/b": { detection: PLAIN_DETECTION } };

		expect(storedDetections(stored)).toEqual({ "/b": PLAIN_DETECTION });
	});

	it("reads nothing from a store that holds no record", () => {
		expect(storedDetections(["/a"])).toEqual({});
	});
});

describe("detectionEntries", () => {
	it("offers to ignore whitespace and detect moved and copied lines", () => {
		expect(detectionEntries(PLAIN_DETECTION)).toEqual([
			{
				text: "Ignore whitespace",
				checked: false,
				enabled: true,
				chosen: { ...PLAIN_DETECTION, ignoreWhitespace: true },
			},
			{
				text: "Detect lines moved within the file",
				checked: false,
				enabled: true,
				chosen: { ...PLAIN_DETECTION, moves: true },
			},
			{
				text: "Detect lines moved or copied from other files",
				checked: false,
				enabled: true,
				chosen: { ...PLAIN_DETECTION, copies: true },
			},
		]);
	});

	it("holds moves within the file detected while copies are, as git detects both", () => {
		const [, moves] = detectionEntries({ ...PLAIN_DETECTION, copies: true });

		expect([moves?.checked, moves?.enabled]).toEqual([true, false]);
	});
});
