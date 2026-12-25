import { describe, expect, it } from "vitest";
import { joinMessage, splitMessage } from "./message-parts.js";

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
		{
			name: "several blank lines above the body",
			message: "subject\n\n \n  body",
			body: "  body",
		},
		{
			name: "carriage returns",
			message: "subject\r\n\r\none\r\ntwo\r\n",
			body: "one\ntwo",
		},
		{
			name: "blank lines around it",
			message: "\n\nsubject\n\nbody\n\n",
			body: "body",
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
