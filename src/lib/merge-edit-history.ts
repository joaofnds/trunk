/** An edit to the output, as the field it is typed in reports it. */
export interface OutputEdit {
	/** The output before the edit, with the line endings it is saved with. */
	readonly previous: string;
	/** What the field holds now, where every line ends in a bare newline. */
	readonly value: string;
	/** The line ending text typed into the file takes. */
	readonly ending: string;
	/** The range the edit replaced, when the field knows it. */
	readonly range?: { readonly start: number; readonly end: number };
}

interface Change {
	readonly at: number;
	readonly before: string;
	readonly after: string;
}

/** The output after an edit. Only the edited range changes, so the lines
 *  around it keep the endings they had, in a file that mixes them too. */
export function editedOutput({
	previous,
	value,
	ending,
	range,
}: OutputEdit): string {
	if (ending === "\n" && !previous.includes("\r")) return value;

	let from = 0;
	let start = 0;
	const prefixLimit = range ? Math.min(range.start, range.end) : value.length;
	while (from < previous.length && start < prefixLimit) {
		const cr = previous[from] === "\r";
		if ((cr ? "\n" : previous[from]) !== value[start]) break;

		from += cr && previous[from + 1] === "\n" ? 2 : 1;
		start++;
	}

	let to = previous.length;
	let end = value.length;
	const suffixLimit = range?.end ?? start;
	while (to > from && end > suffixLimit) {
		const last = previous[to - 1];
		if ((last === "\r" ? "\n" : last) !== value[end - 1]) break;

		const crlf = last === "\n" && to - 1 > from && previous[to - 2] === "\r";
		to -= crlf ? 2 : 1;
		end--;
	}

	return (
		previous.slice(0, from) +
		value.slice(start, end).replaceAll("\n", ending) +
		previous.slice(to)
	);
}

/** Reads each edit of one output, undo and redo among them. The field undoes
 *  in bare newlines and may undo several edits at once, so the changes to an
 *  output whose endings that would lose are kept here to take back. */
export class MergeEditHistory {
	readonly #changes: Change[] = [];
	/** How many of the changes are made, the rest being undone. */
	#made = 0;
	#last: string | undefined;

	/** The output after `edit`, which `inputType` says the kind of as an input
	 *  event does. */
	read(edit: OutputEdit, inputType: string): string {
		if (edit.previous !== this.#last) {
			this.#changes.length = 0;
			this.#made = 0;
		}

		this.#last = this.#retrace(edit, inputType) ?? this.#type(edit);
		return this.#last;
	}

	/** Undoes or redoes changes until the output reads as the field does, or
	 *  returns nothing when it never does. */
	#retrace(
		{ previous, value }: OutputEdit,
		inputType: string,
	): string | undefined {
		const undoes = inputType === "historyUndo";
		if (!undoes && inputType !== "historyRedo") return undefined;

		const steps = undoes
			? this.#changes.slice(0, this.#made).reverse().map(inverse)
			: this.#changes.slice(this.#made);
		let output = previous;
		for (const [i, step] of steps.entries()) {
			output = made(step, output);
			if (output.replace(/\r\n?/g, "\n") === value) {
				this.#made += undoes ? -(i + 1) : i + 1;
				return output;
			}
		}

		return undefined;
	}

	#type(edit: OutputEdit): string {
		const { previous, ending } = edit;
		const next = editedOutput(edit);
		if (this.#changes.length > 0 || mixesEndings(previous, ending)) {
			const undone = this.#changes.length - this.#made;
			this.#changes.splice(this.#made, undone, changeBetween(previous, next));
			this.#made++;
		}

		return next;
	}
}

function inverse({ at, before, after }: Change): Change {
	return { at, before: after, after: before };
}

function made({ at, before, after }: Change, output: string): string {
	return output.slice(0, at) + after + output.slice(at + before.length);
}

/** Whether any line ends in something other than `ending`. */
function mixesEndings(output: string, ending: string): boolean {
	return ending === "\n"
		? output.includes("\r")
		: /\r(?!\n)|(?<!\r)\n/.test(output);
}

function changeBetween(previous: string, next: string): Change {
	const common = Math.min(previous.length, next.length);
	let at = 0;
	while (at < common && previous[at] === next[at]) at++;

	let tail = 0;
	while (
		tail < common - at &&
		previous[previous.length - tail - 1] === next[next.length - tail - 1]
	) {
		tail++;
	}

	return {
		at,
		before: previous.slice(at, previous.length - tail),
		after: next.slice(at, next.length - tail),
	};
}
