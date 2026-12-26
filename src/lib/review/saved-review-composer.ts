import type { FileLines } from "../command-replies.js";
import { isSavedRecord, savedOption } from "../settings/saved-values.js";
import type {
	ReviewComposerCapture,
	ReviewComposerMode,
	ReviewComposerTarget,
} from "./composer-target.js";

export interface ReviewUpdateComposer {
	readonly target: ReviewComposerTarget;
	readonly captured: ReviewComposerCapture;
	readonly mode: ReviewComposerMode;
	/** Text until it matches a review, since the one it names may be gone. */
	readonly reviewId: string | null;
	readonly text: string;
}

const INVALID =
	"The saved comment snapshot is invalid; it has been retained for recovery.";
const NO_TARGET =
	"The saved comment target cannot be restored; it has been retained for recovery.";

/** Reads the comment that was being written when an update restarted the app.
 *  Throws for one this version cannot reopen, which stays saved. */
export function readReviewUpdateSnapshot(
	saved: unknown,
): ReviewUpdateComposer | null {
	if (saved === null || saved === undefined) return null;

	const composer = new SavedFields(saved);
	const target = readTarget(composer.under("target"));
	const captured = composer.under("captured");
	const lines = readLines(captured.under(nameOfLines(captured)));
	if (lines.file_path !== target.filePath) throw new Error(INVALID);

	return {
		target,
		mode: composer.option("mode", ["diff", "full-file"]),
		text: composer.text("text"),
		reviewId: composer.textOrNull("reviewId"),
		captured: {
			cachedExcerpt: captured.text("cachedExcerpt"),
			wholeFile: captured.flag("wholeFile"),
			lines,
		},
	};
}

/** The version this one updates may have saved the lines as an anchor. */
function nameOfLines(captured: SavedFields): "lines" | "anchor" {
	return captured.has("lines") ? "lines" : "anchor";
}

function readTarget(target: SavedFields): ReviewComposerTarget {
	const context = target.option("context", ["normal"]);
	const filePath = target.text("filePath");
	const commitOid = target.textOrNull("commitOid");
	const kind = target.option("kind", [
		"commit",
		"staged",
		"unstaged",
		"current_file",
	]);

	if (kind === "commit" && commitOid !== null) {
		return { context, kind, commitOid, filePath };
	}

	if (kind !== "commit" && commitOid === null) {
		return { context, kind, commitOid, filePath };
	}

	throw new Error(NO_TARGET);
}

function readLines(lines: SavedFields): FileLines {
	const start_line = lines.line("start_line");
	const end_line = lines.line("end_line");
	if (end_line < start_line) throw new Error(INVALID);

	return {
		file_path: lines.text("file_path"),
		source: lines.option("source", ["Diff", "FullFile"]),
		side: lines.option("side", ["Old", "New"]),
		start_line,
		end_line,
	};
}

class SavedFields {
	readonly #fields: Readonly<Record<string, unknown>>;

	constructor(saved: unknown) {
		if (!isSavedRecord(saved)) throw new Error(INVALID);

		this.#fields = { ...saved };
	}

	under(name: string): SavedFields {
		return new SavedFields(this.#fields[name]);
	}

	has(name: string): boolean {
		return name in this.#fields;
	}

	text(name: string): string {
		const value = this.#fields[name];
		if (typeof value !== "string") throw new Error(INVALID);

		return value;
	}

	textOrNull(name: string): string | null {
		return this.#fields[name] === null ? null : this.text(name);
	}

	option<T extends string>(name: string, options: readonly T[]): T {
		const value = savedOption(this.#fields[name], options);
		if (value === undefined) throw new Error(INVALID);

		return value;
	}

	/** A line's number, which counts from 1. */
	line(name: string): number {
		const value = this.#fields[name];
		if (
			typeof value !== "number" ||
			!Number.isSafeInteger(value) ||
			value < 1
		) {
			throw new Error(INVALID);
		}

		return value;
	}

	/** A mark that versions before it left out. */
	flag(name: string): boolean {
		const value = this.#fields[name] ?? false;
		if (typeof value !== "boolean") throw new Error(INVALID);

		return value;
	}
}
