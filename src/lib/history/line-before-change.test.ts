import { describe, expect, it } from "vitest";
import { hunkOf } from "../../__tests__/helpers/hunk-of.js";
import { lineBeforeChange } from "./line-before-change.js";

describe("lineBeforeChange", () => {
	it("keeps the line where the file did not change", () => {
		expect(lineBeforeChange([], 12)).toBe(12);
	});

	it("keeps a line above every hunk", () => {
		expect(lineBeforeChange([hunkOf("@@ -10,2 +10,3 @@")], 4)).toBe(4);
	});

	it("shifts a line below a hunk by the lines it added and removed", () => {
		expect(lineBeforeChange([hunkOf("@@ -3,2 +3,4 @@")], 9)).toBe(7);
	});

	it("adds up the shift of every hunk above the line", () => {
		const hunks = [hunkOf("@@ -3,2 +3,4 @@"), hunkOf("@@ -10,0 +13,3 @@")];

		expect(lineBeforeChange(hunks, 20)).toBe(15);
	});

	it("maps a replacing line to the line it replaced at that place", () => {
		const hunks = [hunkOf("@@ -1,2 +0,0 @@"), hunkOf("@@ -8,3 +6,2 @@")];

		expect(lineBeforeChange(hunks, 7)).toBe(9);
	});

	it("maps a replacing line past the replaced ones to the last replaced line", () => {
		expect(lineBeforeChange([hunkOf("@@ -3,2 +3,4 @@")], 6)).toBe(4);
	});

	it("maps an added line to the line above where it went in", () => {
		expect(lineBeforeChange([hunkOf("@@ -5,0 +6,3 @@")], 7)).toBe(5);
	});

	it("maps a line added at the top to the first line", () => {
		expect(lineBeforeChange([hunkOf("@@ -0,0 +1,2 @@")], 2)).toBe(1);
	});

	it("maps the line below a removal past the removed lines", () => {
		expect(lineBeforeChange([hunkOf("@@ -5,2 +4,0 @@")], 5)).toBe(7);
	});
});
