import { untrack } from "svelte";
import type { FileDiff, Side } from "./command-replies.js";
import type { DiffNav } from "./diff-nav.js";
import type { BlockSource } from "./markdown.js";

/** A line of one version of a file, and the thread on it when the reader goes
 *  there to read one. */
export interface SourceLine {
	readonly line: number;
	readonly side: Side;
	readonly threadId?: string;
}

interface SourceJumpView {
	/** What the diff is of. A jump ends when it changes. */
	subject(): string;
	files(): readonly FileDiff[];
	/** The view of the source, or null while none is on the page. */
	nav(): DiffNav | null;
	/** Whether the diff shows its file rendered rather than its source. */
	rendered(): boolean;
}

/** Goes to a line of the diff, showing the source of a rendered file for it.
 *  Construct during component initialisation: a jump made before the source is
 *  drawn lands once it is. */
export class SourceJump {
	/** The jump that shows the source, with where it goes until it lands. */
	#jump = $derived.by((): { readonly to: SourceLine | null } | null => {
		this.view.subject();
		return null;
	});

	constructor(private readonly view: SourceJumpView) {
		$effect(() => {
			const to = this.#jump?.to;
			const nav = view.nav();
			if (!to || !nav?.isReady()) return;

			this.#jump = { to: null };
			untrack(() => this.#scroll(nav, to));
		});
	}

	/** Whether the diff shows its source for a jump, whatever the reader
	 *  chose. */
	get showsSource(): boolean {
		return this.#jump !== null;
	}

	/** Goes back to how the reader chose to see the file. */
	end(): void {
		this.#jump = null;
	}

	/** Goes to a line. One no hunk shows lands on the comment between the hunks
	 *  for it, and one drawn nowhere on the first hunk, so its file is at least
	 *  in view. */
	to(line: SourceLine): void {
		const nav = this.view.nav();
		if (nav?.isReady() && !this.view.rendered()) this.#scroll(nav, line);
		else this.#jump = { to: line };
	}

	/** Goes to the source of a block of a rendered document. A document shown in
	 *  hunks can start the block above the lines its change shows, so it goes to
	 *  the first of them that is shown. */
	toBlock({ first, last, side }: BlockSource): void {
		const version = side === "old" ? "Old" : "New";
		let line = first;
		while (line <= last && !this.#hunkAt(line, version)) line++;

		this.to({ line: line > last ? first : line, side: version });
	}

	#scroll(nav: DiffNav, { line, side, threadId }: SourceLine): void {
		if (threadId && nav.scrollToRangeThread(threadId)) return;

		const hunk = this.#hunkAt(line, side);
		if (hunk && nav.ordinalOf(hunk.path, hunk.hunkIndex) >= 0) {
			nav.scrollToLine(hunk.path, hunk.hunkIndex, hunk.lineIndex);
			return;
		}

		const drawn = this.view
			.files()
			.some(({ path }) => nav.scrollToThread(path, side, line));
		if (!drawn) nav.scrollToHunk(0);
	}

	/** The hunk whose lines on `side` run past `line`, and the line's place in
	 *  it, -1 when the hunk leaves it out. */
	#hunkAt(line: number, side: Side) {
		for (const { path, hunks } of this.view.files())
			for (const [hunkIndex, hunk] of hunks.entries()) {
				const [start, count] =
					side === "Old"
						? [hunk.old_start, hunk.old_lines]
						: [hunk.new_start, hunk.new_lines];
				if (line < start || line >= start + count) continue;

				const lineIndex = hunk.lines.findIndex(
					({ old_lineno, new_lineno }) =>
						(side === "Old" ? old_lineno : new_lineno) === line,
				);
				return { path, hunkIndex, lineIndex };
			}

		return null;
	}
}
