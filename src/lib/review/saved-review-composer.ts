import type { Anchor } from "../command-replies.js";
import { savedOption } from "../settings/preferences.js";
import type {
	ReviewComposerTarget,
	ReviewUpdateComposer,
} from "./review-composer.svelte.js";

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
	const anchor = readAnchor(captured.under("anchor"));
	if (anchor.file_path !== target.filePath) throw new Error(INVALID);

	return {
		target,
		mode: composer.option("mode", ["diff", "full-file"]),
		text: composer.text("text"),
		reviewId: composer.textOrNull("reviewId"),
		captured: {
			cachedExcerpt: captured.text("cachedExcerpt"),
			wholeFile: captured.flag("wholeFile"),
			anchor,
		},
	};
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
	target.mustBeNull("compareBaseOid");

	const compareBaseOid = null;
	if (kind === "commit" && commitOid !== null)
		return { context, kind, commitOid, compareBaseOid, filePath };
	if (kind !== "commit" && commitOid === null)
		return { context, kind, commitOid, compareBaseOid, filePath };

	throw new Error(NO_TARGET);
}

function readAnchor(anchor: SavedFields): Anchor {
	const start_line = anchor.line("start_line");
	const end_line = anchor.line("end_line");
	if (end_line < start_line) throw new Error(INVALID);

	return {
		commit_oid: anchor.text("commit_oid"),
		file_path: anchor.text("file_path"),
		source: anchor.option("source", ["Diff", "FullFile"]),
		side: anchor.option("side", ["Old", "New"]),
		start_line,
		end_line,
	};
}

/** A saved object whose fields are read as what they should be, or not at
 *  all. */
class SavedFields {
	readonly #fields: Readonly<Record<string, unknown>>;

	constructor(saved: unknown) {
		if (typeof saved !== "object" || saved === null || Array.isArray(saved))
			throw new Error(INVALID);

		this.#fields = { ...saved };
	}

	under(name: string): SavedFields {
		return new SavedFields(this.#fields[name]);
	}

	text(name: string): string {
		const value = this.#fields[name];
		if (typeof value !== "string") throw new Error(INVALID);

		return value;
	}

	textOrNull(name: string): string | null {
		return this.#fields[name] === null ? null : this.text(name);
	}

	mustBeNull(name: string): void {
		if (this.#fields[name] !== null) throw new Error(INVALID);
	}

	option<T extends string>(name: string, options: readonly T[]): T {
		const value = savedOption(this.#fields[name], options);
		if (value === undefined) throw new Error(INVALID);

		return value;
	}

	/** A line's number, which counts from 1. */
	line(name: string): number {
		const value = this.#fields[name];
		if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 1)
			throw new Error(INVALID);

		return value;
	}

	/** A mark that versions before it left out. */
	flag(name: string): boolean {
		const value = this.#fields[name] ?? false;
		if (typeof value !== "boolean") throw new Error(INVALID);

		return value;
	}
}
