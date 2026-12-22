import { describe, expect, it } from "vitest";
import { joinMessage, splitMessage, withoutComments } from "./message-parts.js";

describe("splitMessage", () => {
	it.each([
		{ name: "a subject alone", message: "subject", body: "" },
		{
			name: "the blank line git asks for",
			message: "subject\n\nbody",
			body: "body",
		},
		{ name: "no blank line", message: "subject\nbody", body: "body" },
		{
			name: "an indented body of two paragraphs",
			message: "subject\n\n  one\n\ntwo",
			body: "  one\n\ntwo",
		},
	])("splits a message with $name", ({ message, body }) => {
		expect(splitMessage(message)).toEqual({ summary: "subject", body });
	});
});

describe("joinMessage", () => {
	it("puts a blank line between the summary and the body", () => {
		expect(joinMessage({ summary: " subject ", body: "\nbody\n" })).toBe(
			"subject\n\nbody",
		);
	});

	it("is the summary alone when the body is blank", () => {
		expect(joinMessage({ summary: "subject", body: " \n" })).toBe("subject");
	});
});

describe("withoutComments", () => {
	it("drops the lines git comments in the message", () => {
		expect(withoutComments("subject\n# Conflicts:\n#\ta.ts\n\nbody\n")).toBe(
			"subject\n\nbody",
		);
	});
});
