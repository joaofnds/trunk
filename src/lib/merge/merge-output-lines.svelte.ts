import { mergeLineHeight } from "./merge-line-height.js";
import {
	type OutputSeam,
	type OutputSource,
	outputLineStarts,
} from "./merge-parser.js";

/** A longer or larger output stays out of the syntax parser and is drawn with
 *  no line numbers. */
const MAX_PAINTED_LENGTH = 128 * 1024;
const MAX_PAINTED_LINES = 1000;

interface OutputLinesView {
	readonly text: string;
	/** How many columns a line wraps at, or 0 while lines do not wrap. */
	readonly wrapColumns: number;
	/** The side each newline-separated line of the text was taken from, or null
	 *  while the output is typed. */
	readonly sources: readonly OutputSource[] | null;
	readonly seams: readonly OutputSeam[];
}

/** The merged output as the text area shows it, line by line, with where each
 *  line came from and how far down the seams sit. */
export class OutputLines {
	readonly #view: OutputLinesView;

	constructor(view: OutputLinesView) {
		this.#view = view;
	}

	/** The text as the area shows it. The area reads CR and CRLF as a newline,
	 *  while the merge editor keeps the original line endings for saving picks. */
	readonly shown = $derived.by(() => this.#view.text.replace(/\r\n?/g, "\n"));

	readonly #counted = $derived.by(() =>
		this.#view.text.length > MAX_PAINTED_LENGTH
			? null
			: this.shown.split("\n", MAX_PAINTED_LINES + 1),
	);

	/** The lines shown, or null where the output is too large to paint them. */
	readonly painted: readonly string[] | null = $derived.by(() => {
		const lines = this.#counted;
		return lines === null || lines.length > MAX_PAINTED_LINES ? null : lines;
	});

	readonly heights: readonly number[] = $derived.by(
		() => this.painted?.map((line) => this.#heightOf(line)) ?? [],
	);

	/** Where each newline-separated line of the text starts among those shown,
	 *  which a carriage return no newline follows breaks further. */
	readonly #starts = $derived.by(() => outputLineStarts(this.#view.text));

	/** The side each painted line was taken from, or null where none is known. */
	readonly sources: readonly OutputSource[] | null = $derived.by(() => {
		const { text, sources } = this.#view;
		const painted = this.painted;
		if (painted === null || sources === null) return null;
		if (sources.length !== text.split("\n").length) return null;

		const starts = this.#starts;
		if (starts === null) return sources;

		return sources.flatMap((source, line) =>
			new Array<OutputSource>(starts[line + 1] - starts[line]).fill(source),
		);
	});

	/** How far from the first line's top each conflict's seam sits. */
	readonly seamTops: ReadonlyMap<number, number> = $derived.by(() => {
		const tops = new Map<number, number>();
		const { seams } = this.#view;
		if (seams.length === 0) return tops;

		const lines = this.painted ?? this.shown.split("\n");
		let top = 0;
		let next = 0;
		for (const seam of seams) {
			const line = this.#starts?.[seam.line] ?? seam.line;
			while (next < line && next < lines.length) {
				top += this.heights[next] ?? this.#heightOf(lines[next]);
				next++;
			}
			tops.set(seam.region, top);
		}
		return tops;
	});

	#heightOf(line: string): number {
		return mergeLineHeight(line, this.#view.wrapColumns);
	}
}
