import type { FileDiff } from "../command-replies.js";
import { formatSize } from "./binary-file.js";
import { hiddenWhitespace } from "./hidden-whitespace.js";

interface FileNotice {
	readonly title: string;
	readonly text: string;
	readonly hidesWhitespace: boolean;
}

export interface ModeNote {
	readonly about: "link" | "executable";
	readonly words: string;
}

type Words = Omit<FileNotice, "hidesWhitespace">;
type Outcome = "added" | "deleted" | "changed" | "shown";

const NO_DIFF: Words = {
	title: "No changes to show",
	text: "This file has no diff here.",
};

const BINARY_TITLES: Readonly<Record<Outcome, string>> = {
	added: "Binary file added",
	deleted: "Binary file deleted",
	changed: "Binary file changed",
	shown: "Binary file",
};

const EMPTY_FILE: Readonly<Record<Outcome, Words | null>> = {
	added: { title: "Empty file added", text: "This file has no lines." },
	deleted: { title: "Empty file deleted", text: "This file had no lines." },
	changed: null,
	shown: { title: "Empty file", text: "This file has no lines." },
};

const EMBEDDED_REPOSITORY: Words = {
	title: "Embedded repository added",
	text: "This folder has a Git history of its own, so its files are not shown.",
};

/** What a diff says in place of lines, for a file that has none or that the
 *  commit does not hold. */
export function fileNotice(file: FileDiff | null): FileNotice {
	return {
		...wordsFor(file),
		hidesWhitespace: file !== null && file.hidden_whitespace_changes > 0,
	};
}

function wordsFor(file: FileDiff | null): Words {
	if (file === null) return NO_DIFF;

	if (file.is_binary && !keepsContent(file)) {
		return {
			title: BINARY_TITLES[outcomeOf(file)],
			text: sentences(renamedFrom(file), sizeOf(file), modeOf(file)),
		};
	}

	if (file.hidden_whitespace_changes > 0) {
		const hidden = `${hiddenWhitespace(file.hidden_whitespace_changes)}.`;

		return {
			title: "Only whitespace changed",
			text: sentences(renamedFrom(file), hidden, modeOf(file)),
		};
	}

	return unchangedContent(file);
}

function unchangedContent(file: FileDiff): Words {
	const mode = modeOf(file);
	if (file.status === "Renamed" && file.old_path !== null) {
		return {
			title: "Renamed without changes",
			text: sentences(`This file's content matches ${file.old_path}.`, mode),
		};
	}

	if (mode !== null) return { title: "Mode changed", text: mode };

	return isFolder(file) ? EMBEDDED_REPOSITORY : emptyFile(file);
}

/** git lists the files of any other folder, and ends the name of one it cannot
 *  look into with a slash. */
function isFolder({ path }: FileDiff): boolean {
	return path.endsWith("/");
}

function emptyFile(file: FileDiff): Words {
	return EMPTY_FILE[outcomeOf(file)] ?? NO_DIFF;
}

function outcomeOf({ status }: FileDiff): Outcome {
	if (status === null) return "shown";

	if (status === "New") return "added";

	return status === "Deleted" ? "deleted" : "changed";
}

/** A rename or a mode change keeps it, and libgit2 calls the file binary still. */
function keepsContent({ old_id, new_id }: FileDiff): boolean {
	return old_id !== null && old_id === new_id;
}

function renamedFrom({ status, old_path }: FileDiff): string | null {
	return status === "Renamed" && old_path !== null
		? `Renamed from ${old_path}.`
		: null;
}

function modeOf(file: FileDiff): string | null {
	const note = modeNote(file);

	return note === null ? null : `${note.words}.`;
}

/** What a file's mode says that its lines do not. */
export function modeNote(file: FileDiff): ModeNote | null {
	const link = linkWords(file);
	if (link !== null) return { about: "link", words: link };

	const executable = executableWords(file);

	return executable === null
		? null
		: { about: "executable", words: executable };
}

function linkWords({ old_mode: was, new_mode: is }: FileDiff): string | null {
	if (is === "Link") {
		return was === null || was === "Link"
			? "This file is a symbolic link"
			: "This file is now a symbolic link";
	}

	if (was !== "Link") return null;

	return is === null
		? "This file was a symbolic link"
		: "This file is no longer a symbolic link";
}

function executableWords({
	old_mode: was,
	new_mode: is,
}: FileDiff): string | null {
	if (was === "Plain" && is === "Executable") {
		return "This file is now executable";
	}

	return was === "Executable" && is === "Plain"
		? "This file is no longer executable"
		: null;
}

function sizeOf({ old_size: before, new_size: after }: FileDiff): string {
	if (before === null) {
		return after === null
			? "It has no text to show."
			: `Its size is ${formatSize(after)}.`;
	}

	const was = formatSize(before);
	if (after === null) return `Its size was ${was}.`;

	const is = formatSize(after);

	return was === is
		? `Its size is still ${is}.`
		: `Its size went from ${was} to ${is}.`;
}

function sentences(...parts: readonly (string | null)[]): string {
	return parts.filter((part) => part !== null).join(" ");
}
