import { describe, expect, it } from "vitest";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
import { binaryFile } from "../../__tests__/helpers/diff-row-fixture.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import type { FileDiff } from "../command-replies.js";
import { fileNotice } from "./file-notice.js";

const noLines = changedFile([], "docs/guide.md");
const renamed = {
	...noLines,
	status: "Renamed",
	old_path: "guide.md",
} as const;
const sameId = anObjectId("a");
const sameContent = { old_id: sameId, new_id: sameId };
const madeExecutable = { new_mode: "Executable" } as const;
const link = { old_mode: "Link", new_mode: "Link" } as const;

describe(fileNotice, () => {
	it.each<{ what: string; file: FileDiff; title: string; text: string }>([
		{
			what: "a rename that kept the content",
			file: renamed,
			title: "Renamed without changes",
			text: "This file's content matches guide.md.",
		},
		{
			what: "a rename that kept a binary file's content",
			file: { ...binaryFile(), ...renamed, ...sameContent },
			title: "Renamed without changes",
			text: "This file's content matches guide.md.",
		},
		{
			what: "a file made executable",
			file: { ...noLines, ...madeExecutable },
			title: "Mode changed",
			text: "This file is now executable.",
		},
		{
			what: "a file that stopped being executable",
			file: { ...noLines, old_mode: "Executable" },
			title: "Mode changed",
			text: "This file is no longer executable.",
		},
		{
			what: "a binary file made executable",
			file: { ...binaryFile(), ...sameContent, ...madeExecutable },
			title: "Mode changed",
			text: "This file is now executable.",
		},
		{
			what: "a rename that made the file executable",
			file: { ...renamed, ...madeExecutable },
			title: "Renamed without changes",
			text: "This file's content matches guide.md. This file is now executable.",
		},
		{
			what: "a rename of a link",
			file: { ...renamed, ...link },
			title: "Renamed without changes",
			text: "This file's content matches guide.md. This file is a symbolic link.",
		},
		{
			what: "an added file with nothing in it",
			file: { ...noLines, status: "New", new_size: 0 },
			title: "Empty file added",
			text: "This file has no lines.",
		},
		{
			what: "a deleted file that had nothing in it",
			file: { ...noLines, status: "Deleted", old_size: 0 },
			title: "Empty file deleted",
			text: "This file had no lines.",
		},
		{
			what: "a file opened on its own with nothing in it",
			file: { ...noLines, status: null },
			title: "Empty file",
			text: "This file has no lines.",
		},
		{
			what: "a folder that is a repository of its own",
			file: { ...noLines, path: "vendor/tool/", status: "New", new_size: 0 },
			title: "Embedded repository added",
			text: "This folder has a Git history of its own, so its files are not shown.",
		},
		{
			what: "anything else",
			file: noLines,
			title: "No changes to show",
			text: "This file has no diff here.",
		},
	])("tells $what", ({ file, title, text }) => {
		expect(fileNotice(file)).toEqual({ title, text, hidesWhitespace: false });
	});

	it("says a file the commit does not hold has no diff there", () => {
		expect(fileNotice(null)).toEqual({
			title: "No changes to show",
			text: "This file has no diff here.",
			hidesWhitespace: false,
		});
	});

	describe("on a binary file", () => {
		it.each<{
			what: string;
			file: Partial<FileDiff>;
			title: string;
			text: string;
		}>([
			{
				what: "a changed file",
				file: { old_size: 6, new_size: 8 },
				title: "Binary file changed",
				text: "Its size went from 6 bytes to 8 bytes.",
			},
			{
				what: "a changed file whose size reads the same",
				file: { old_size: 2048, new_size: 2049 },
				title: "Binary file changed",
				text: "Its size is still 2.05 KB.",
			},
			{
				what: "an added file",
				file: { status: "New", old_size: null, new_size: 2048 },
				title: "Binary file added",
				text: "Its size is 2.05 KB.",
			},
			{
				what: "a deleted file",
				file: { status: "Deleted", old_size: 5, new_size: null },
				title: "Binary file deleted",
				text: "Its size was 5 bytes.",
			},
			{
				what: "a file opened on its own",
				file: { status: null, old_size: null, new_size: 3 },
				title: "Binary file",
				text: "Its size is 3 bytes.",
			},
			{
				what: "a file whose sizes are not known",
				file: { old_size: null, new_size: null },
				title: "Binary file changed",
				text: "It has no text to show.",
			},
			{
				what: "a file renamed and changed",
				file: { status: "Renamed", old_path: "logo.png" },
				title: "Binary file changed",
				text: "Renamed from logo.png. Its size went from 6 bytes to 8 bytes.",
			},
			{
				what: "a file changed and made executable",
				file: madeExecutable,
				title: "Binary file changed",
				text: "Its size went from 6 bytes to 8 bytes. This file is now executable.",
			},
		])("tells $what", ({ file, title, text }) => {
			expect(fileNotice({ ...binaryFile(), ...file })).toEqual({
				title,
				text,
				hidesWhitespace: false,
			});
		});
	});

	describe("when whitespace changes are hidden", () => {
		it("says how many there are", () => {
			expect(fileNotice({ ...noLines, hidden_whitespace_changes: 3 })).toEqual({
				title: "Only whitespace changed",
				text: "3 whitespace changes are hidden.",
				hidesWhitespace: true,
			});
		});

		it("says a renamed file has them too", () => {
			expect(fileNotice({ ...renamed, hidden_whitespace_changes: 1 })).toEqual({
				title: "Only whitespace changed",
				text: "Renamed from guide.md. 1 whitespace change is hidden.",
				hidesWhitespace: true,
			});
		});
	});
});
