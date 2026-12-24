import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
	exactly,
	number,
	parse,
	repository,
	UsageError,
} from "./command-line.js";

describe("parse", () => {
	it("reads a gesture's words, then what its options say", () => {
		const line = parse([
			"click",
			"option",
			"add total",
			"--starting",
			"--in",
			"main",
			"--with",
			"Shift+Meta",
			"--times",
			"2",
			"--middle",
		]);

		expect(line).toEqual({
			verb: "click",
			words: ["option", "add total"],
			options: {
				starting: true,
				within: "main",
				held: { shift: true, meta: true },
				times: 2,
				button: "middle",
			},
		});
	});

	it("takes a word that looks like an option where the gesture takes a word", () => {
		expect(parse(["type", "textbox", "Search", "--in"]).words).toEqual([
			"textbox",
			"Search",
			"--in",
		]);
	});

	it("leaves every word of a verb that is no gesture as it was typed", () => {
		expect(parse(["choose", "Reset...", "--in"])).toEqual({
			verb: "choose",
			words: ["Reset...", "--in"],
			options: {},
		});
	});

	it.each([
		[
			"a name left unquoted",
			["click", "button", "Open", "Repository"],
			'click does not take "Repository" there; quote a name or text that holds spaces, and end with any of --in, --starting, --with, --times, --middle',
		],
		[
			"an option the gesture has no use for",
			["hover", "button", "Commit", "--times", "2"],
			'hover does not take "--times" there; quote a name or text that holds spaces, and end with any of --in, --starting',
		],
		[
			"an option with no value after it",
			["click", "button", "Commit", "--in"],
			"--in takes a value",
		],
		[
			"a modifier the keyboard does not have",
			["click", "button", "Commit", "--with", "Hyper"],
			'"Hyper" is not Meta, Shift, Ctrl or Alt',
		],
		[
			"too few words",
			["click", "button"],
			"click takes 2 arguments and got 1; quote a name or text that holds spaces",
		],
	])("refuses %s", (_what, args, message) => {
		expect(() => parse(args)).toThrow(new UsageError(message));
	});
});

describe("exactly", () => {
	it("refuses a name left unquoted, rather than cutting it at a space", () => {
		const line = parse(["list", "tab", "panel"]);

		expect(() => exactly(line, 1)).toThrow(
			new UsageError(
				"list takes 1 arguments and got 2; quote a name or text that holds spaces",
			),
		);
	});
});

describe("number", () => {
	it("reads a distance back the way", () => {
		expect(number("-120")).toBe(-120);
	});

	it.each(["", "12px", "1.5"])('refuses "%s"', (word) => {
		expect(() => number(word)).toThrow(UsageError);
	});
});

describe("repository", () => {
	it("makes a path on this machine absolute", () => {
		expect(repository("repos/kitchen-sink")).toBe(
			resolve("repos/kitchen-sink"),
		);
	});

	it("leaves the name of a repository on another machine as it was typed", () => {
		expect(repository("tailnet://delta/tmp/x")).toBe("tailnet://delta/tmp/x");
	});
});
