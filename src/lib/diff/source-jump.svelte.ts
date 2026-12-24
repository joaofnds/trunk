import { untrack } from "svelte";
import type { FileDiff, Side, ThreadId } from "../command-replies.js";
import type { BlockSource } from "../markdown.js";
import type { DiffNav } from "./diff-nav.js";

interface SourceLine {
	readonly line: number;
	readonly side: Side;
	readonly threadId?: ThreadId;
}

interface SourceJumpView {
	subject(): string;
	file(): FileDiff | null;
	nav(): DiffNav | null;
	rendered(): boolean;
}

export class SourceJump {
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

	get showsSource(): boolean {
		return this.#jump !== null;
	}

	end(): void {
		this.#jump = null;
	}

	/** A line drawn nowhere lands on the first hunk, so its file is at least
	 *  in view. */
	to(line: SourceLine): void {
		const nav = this.view.nav();
		if (nav?.isReady() && !this.view.rendered()) this.#scroll(nav, line);
		else this.#jump = { to: line };
	}

	/** A document shown in hunks can start the block above the lines its
	 *  change shows. */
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
			nav.scrollToLine(hunk);
			return;
		}

		const path = this.view.file()?.path;
		const drawn =
			path !== undefined && nav.scrollToThread({ path, side, startLine: line });
		if (!drawn) nav.scrollToHunk(0);
	}

	#hunkAt(line: number, side: Side) {
		const file = this.view.file();
		if (file === null) return null;

		for (const [hunkIndex, hunk] of file.hunks.entries()) {
			const [start, count] =
				side === "Old"
					? [hunk.old_start, hunk.old_lines]
					: [hunk.new_start, hunk.new_lines];
			if (line < start || line >= start + count) continue;

			const lineIndex = hunk.lines.findIndex(
				({ old_lineno, new_lineno }) =>
					(side === "Old" ? old_lineno : new_lineno) === line,
			);
			return { path: file.path, hunkIndex, lineIndex };
		}

		return null;
	}
}
