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
	it("maps git2 delta statuses onto the staging vocabulary", () => {
		const list = toFileStatusList([
			aChangedFile("a.ts", "Added"),
			aChangedFile("b.ts", "Deleted"),
			aChangedFile("c.ts", "Copied"),
		]);
		expect(list.map((f) => f.status)).toEqual(["New", "Deleted", "Modified"]);
	});

	it("falls back to Modified for a status it does not know", () => {
		const list = toFileStatusList([
			aChangedFile("a.ts", "Typechange" as never),
		]);
		expect(list[0].status).toBe("Modified");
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
	it("maps one git2 delta status onto the staging vocabulary", () => {
		expect(fileStatusOf("Added")).toBe("New");
		expect(fileStatusOf("Untracked")).toBe("New");
		expect(fileStatusOf("Renamed")).toBe("Renamed");
	});

	it("falls back to Modified for a status it does not know", () => {
		expect(fileStatusOf("Typechange" as never)).toBe("Modified");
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
		unstaged: FileStatus[],
		staged: FileStatus[] = [],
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
