import { onDestroy, untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { MergedSpan } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";
import type { Scheduler } from "../scheduler.js";

/** The highlighted spans of each line that has any, by line number from 1. */
export type LineSpans = Readonly<Record<number, readonly MergedSpan[]>>;

interface Highlighted {
	readonly path: string;
	readonly lines: readonly string[];
	readonly spans: LineSpans;
}

interface OutputSyntaxView {
	readonly filePath: string;
	/** The lines to highlight, or null where the output is too large to. */
	readonly lines: readonly string[] | null;
}

/**
 * The syntax colors of the merged output, which follow the text as it is typed.
 * Construct during component initialisation.
 */
export class OutputSyntax {
	readonly #view: OutputSyntaxView;
	#highlighted = $state.raw<Highlighted | null>(null);
	#unsupportedPath: string | null = null;

	constructor(view: OutputSyntaxView, scheduler: Scheduler) {
		this.#view = view;
		const reads = new CoalescedTask(scheduler, () => this.#read());
		$effect(() => {
			void view.filePath;
			void view.lines;
			untrack(() => reads.invalidate());
		});
		onDestroy(() => reads.dispose());
	}

	/** The spans to paint, or null where the text is painted plain. The lines an
	 *  edit left alone keep theirs until the edited text is highlighted. */
	readonly spans: LineSpans | null = $derived.by(() => {
		const { filePath, lines } = this.#view;
		const highlighted = this.#highlighted;
		if (highlighted?.path !== filePath || lines === null) return null;

		return carriedSpans(highlighted, lines);
	});

	async #read(): Promise<void> {
		const { filePath, lines } = this.#view;
		const text = lines?.join("\n") ?? "";
		if (lines === null || text === "" || filePath === this.#unsupportedPath) {
			this.#highlighted = null;
			return;
		}

		const spans = await safeInvoke("highlight_merge_output", {
			filePath,
			text,
		});
		if (spans === null) this.#unsupportedPath = filePath;
		if (this.#view.filePath !== filePath || this.#view.lines !== lines) return;

		this.#highlighted =
			spans === null || Object.keys(spans).length === 0
				? null
				: { path: filePath, lines, spans };
	}
}

/** The spans of the lines `now` still starts and ends with, at the numbers
 *  those lines have now. */
function carriedSpans(before: Highlighted, now: readonly string[]): LineSpans {
	if (before.lines === now) return before.spans;

	const spans: Record<number, readonly MergedSpan[]> = {};
	const carry = (from: number, to: number) => {
		const carried = before.spans[from + 1];
		if (carried !== undefined) spans[to + 1] = carried;
	};

	let first = 0;
	while (first < now.length && now[first] === before.lines[first]) {
		carry(first, first);
		first++;
	}
	let old = before.lines.length - 1;
	let next = now.length - 1;
	while (old >= first && next >= first && now[next] === before.lines[old]) {
		carry(old, next);
		old--;
		next--;
	}
	return spans;
}
