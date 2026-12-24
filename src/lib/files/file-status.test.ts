import { describe, expect, it } from "vitest";
import { aChangedFile } from "../../__tests__/helpers/changed-file.js";
import type {
	FileDiff,
	FileStatus,
	WorkingTreeStatus,
} from "../command-replies.js";
import {
	fileStatusOf,
	listsSameFiles,
	toFileStatusList,
} from "./file-status.js";

describe("toFileStatusList", () => {
	it("names each status as the staging lists do", () => {
		const list = toFileStatusList([
			aChangedFile("a.ts", "Added"),
			aChangedFile("b.ts", "Deleted"),
		]);
		expect(list.map((f) => f.status)).toEqual(["New", "Deleted"]);
	});

	it("carries a rename's old path through to the file list", () => {
		const renamed: FileDiff = {
			...aChangedFile("math-util.ts", "Renamed"),
			old_path: "util.ts",
		};
		expect(toFileStatusList([renamed])[0]).toEqual({
			path: "math-util.ts",
			old_path: "util.ts",
			status: "Renamed",
			is_binary: false,
		});
	});

	it("leaves old_path null for a file that was not renamed", () => {
		expect(toFileStatusList([aChangedFile("a.ts")])[0].old_path).toBeNull();
	});
});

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
	const modified = (path: string): FileStatus => ({
		path,
		old_path: null,
		status: "Modified",
		is_binary: false,
	});
	const lists = (
		unstaged: readonly FileStatus[],
		staged: readonly FileStatus[] = [],
	): WorkingTreeStatus => ({ unstaged, staged, conflicted: [] });

	it("holds for two reads of the same files", () => {
		expect(
			listsSameFiles(lists([modified("a.ts")]), lists([modified("a.ts")])),
		).toBe(true);
	});

	it("fails when a file moves to another section", () => {
		expect(
			listsSameFiles(lists([modified("a.ts")]), lists([], [modified("a.ts")])),
		).toBe(false);
	});

	it("fails when a file leaves the lists", () => {
		expect(listsSameFiles(lists([modified("a.ts")]), lists([]))).toBe(false);
	});

	it("fails when a file's status changes", () => {
		const deleted: FileStatus = { ...modified("a.ts"), status: "Deleted" };

		expect(listsSameFiles(lists([modified("a.ts")]), lists([deleted]))).toBe(
			false,
		);
	});
});
