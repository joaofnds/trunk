import { describe, expect, it } from "vitest";
import {
	fileStatusOf,
	listsSameFiles,
	pathAtHead,
	toFileStatusList,
} from "./file-status.js";
import type {
	FileDiff,
	FileStatus,
	FileStatusType,
	WorkingTreeStatus,
} from "./types.js";

function fd(path: string, status: FileDiff["status"] = "Modified"): FileDiff {
	return {
		path,
		old_path: null,
		status,
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
	};
}

describe("toFileStatusList", () => {
	it("maps git2 delta statuses onto the staging vocabulary", () => {
		const list = toFileStatusList([
			fd("a.ts", "Added"),
			fd("b.ts", "Deleted"),
			fd("c.ts", "Copied"),
		]);
		expect(list.map((f) => f.status)).toEqual(["New", "Deleted", "Modified"]);
	});

	it("falls back to Modified for a status it does not know", () => {
		const list = toFileStatusList([fd("a.ts", "Typechange" as never)]);
		expect(list[0].status).toBe("Modified");
	});

	it("carries a rename's old path through to the file list", () => {
		const renamed: FileDiff = {
			...fd("math-util.ts", "Renamed"),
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
		expect(toFileStatusList([fd("a.ts")])[0].old_path).toBeNull();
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

describe("pathAtHead", () => {
	const file = (
		path: string,
		status: FileStatusType,
		old_path: string | null = null,
	): FileStatus => ({ path, old_path, status, is_binary: false });
	const lists = (
		unstaged: FileStatus[],
		staged: FileStatus[] = [],
	): WorkingTreeStatus => ({ unstaged, staged, conflicted: [] });

	it("names an edited file by its own path", () => {
		expect(pathAtHead(lists([file("a.ts", "Modified")]), "a.ts")).toBe("a.ts");
	});

	it("names a staged rename by the path it was moved from", () => {
		const status = lists([], [file("b.ts", "Renamed", "a.ts")]);

		expect(pathAtHead(status, "b.ts")).toBe("a.ts");
	});

	it("names a staged rename edited again by the path it was moved from", () => {
		const status = lists(
			[file("b.ts", "Modified")],
			[file("b.ts", "Renamed", "a.ts")],
		);

		expect(pathAtHead(status, "b.ts")).toBe("a.ts");
	});

	it("names no path for a file git does not track", () => {
		expect(pathAtHead(lists([file("a.ts", "New")]), "a.ts")).toBeNull();
	});

	it("names no path for a staged new file edited again", () => {
		const status = lists([file("a.ts", "Modified")], [file("a.ts", "New")]);

		expect(pathAtHead(status, "a.ts")).toBeNull();
	});

	it("names a file removed from the index but kept on disk by its own path", () => {
		const status = lists([file("a.ts", "New")], [file("a.ts", "Deleted")]);

		expect(pathAtHead(status, "a.ts")).toBe("a.ts");
	});
});
