import { describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import type { FileStatus, WorkingTreeStatus } from "../command-replies.js";
import { fileStatusOf, listsSameFiles } from "./file-status.js";

describe("fileStatusOf", () => {
	it.each([
		["Added", "New"],
		["Untracked", "New"],
		["Renamed", "Renamed"],
		["Typechange", "Typechange"],
		["Conflicted", "Conflicted"],
		["Unknown", "Modified"],
	] as const)("lists a diff's %s file as %s", (status, listed) => {
		expect(fileStatusOf(status)).toBe(listed);
	});
});

describe("listsSameFiles", () => {
	const lists = (
		unstaged: readonly FileStatus[],
		staged: readonly FileStatus[] = [],
	): WorkingTreeStatus => ({ unstaged, staged, conflicted: [] });

	it("holds for two reads of the same files", () => {
		expect(
			listsSameFiles(lists([makeFile("a.ts")]), lists([makeFile("a.ts")])),
		).toBe(true);
	});

	it("fails when a file moves to another section", () => {
		expect(
			listsSameFiles(lists([makeFile("a.ts")]), lists([], [makeFile("a.ts")])),
		).toBe(false);
	});

	it("fails when a file leaves the lists", () => {
		expect(listsSameFiles(lists([makeFile("a.ts")]), lists([]))).toBe(false);
	});

	it("fails when a file's status changes", () => {
		const deleted = makeFile("a.ts", "Deleted");

		expect(listsSameFiles(lists([makeFile("a.ts")]), lists([deleted]))).toBe(
			false,
		);
	});
});
