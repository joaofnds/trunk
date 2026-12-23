import type { OriginRefusal } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import type { ShownFile, ShownLines } from "../files/shown-file.js";
import type {
	FileHistories,
	FileStart,
	HistoryScope,
	PressStart,
	PressStep,
} from "./file-history.js";

/** What a reader pressed for history on: lines of the file one side of a view
 *  shows, or that side's whole file. */
export type PressTarget =
	| { readonly kind: "lines"; readonly shown: ShownLines }
	| { readonly kind: "file"; readonly shown: ShownFile };

/** Where a press stands: under way, failed, refused for the file, or pressed,
 *  with the uncommitted changes it passed and the histories it lists: each
 *  commit's it reached below them, none where no commit holds the lines
 *  pressed. */
export type PressState =
	| { readonly status: "pressing" }
	| { readonly status: "failed"; readonly message: string }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "pressed";
			readonly steps: readonly PressStep[];
			readonly starts: readonly HistoryScope[];
	  };

/** A press and where it stands, with how many times the working tree, the
 *  index or HEAD had changed when it was made. */
export interface Press {
	readonly target: PressTarget;
	readonly state: PressState;
	readonly localWorkChanges: number;
}

/** A press once answered, and the change the side pressed on shows, or null
 *  where that side shows no commit's. */
export interface AnsweredPress {
	readonly press: Press;
	readonly change: string | null;
}

const FAILURES: Record<PressTarget["kind"], string> = {
	lines: "Could not follow these lines",
	file: "Could not read where the file's history starts",
};

/** The press a history is reached by. The answer to one the reader moved on
 *  from is dropped. */
export class HistoryPress {
	readonly #histories: FileHistories;
	#current = $state.raw<Press | null>(null);
	/** Counts the changes to the working tree, the index and HEAD, so a press
	 *  on one of them is current only until the next. */
	#localWorkChanges = $state(0);

	constructor(histories: FileHistories) {
		this.#histories = histories;
	}

	/** The press made last, or null where none was. */
	get current(): Press | null {
		return this.#current;
	}

	/** The histories the press reached, none until it is answered. */
	get starts(): readonly HistoryScope[] {
		const state = this.#current?.state;
		return state?.status === "pressed" ? state.starts : [];
	}

	/** The uncommitted changes the press passed, newest first. */
	get steps(): readonly PressStep[] {
		const state = this.#current?.state;
		return state?.status === "pressed" ? state.steps : [];
	}

	/** Whether the press is the one `target` names, made since the side it was
	 *  made on last changed. */
	isOf(target: PressTarget): boolean {
		const press = this.#current;
		if (press === null || !sameTarget(press.target, target)) return false;

		return (
			press.target.shown.side.type === "commit" ||
			press.localWorkChanges === this.#localWorkChanges
		);
	}

	/** Records that the working tree, the index or HEAD changed. */
	localWorkChanged(): void {
		this.#localWorkChanges++;
	}

	/** Presses `target`, and answers null where the reader moved on before the
	 *  press was answered. */
	async make(target: PressTarget): Promise<AnsweredPress | null> {
		const pressing: Press = {
			target,
			state: { status: "pressing" },
			localWorkChanges: this.#localWorkChanges,
		};
		this.#current = pressing;

		const reached = await this.#reach(target);
		if (this.#current !== pressing) return null;

		const press = { ...pressing, state: reached.state };
		this.#current = press;
		return { press, change: reached.change };
	}

	/** Shows a press made before in place of the last one, or none. */
	restore(press: Press | null): void {
		this.#current = press;
	}

	/** Forgets the press, for a history no press reached. */
	drop(): void {
		this.#current = null;
	}

	async #reach(target: PressTarget): Promise<Reached> {
		try {
			return target.kind === "file"
				? await this.#reachFile(target.shown)
				: await this.#reachLines(target.shown);
		} catch (e) {
			const message = errorMessage(e, FAILURES[target.kind]);
			return { state: { status: "failed", message }, change: null };
		}
	}

	async #reachFile(shown: ShownFile): Promise<Reached> {
		const starts = await this.#histories.fileStarts(shown);
		return {
			state: {
				status: "pressed",
				steps: [],
				starts: starts.map(({ commit, path }) => ({ commit, path })),
			},
			change: changeShown(starts),
		};
	}

	async #reachLines(shown: ShownLines): Promise<Reached> {
		const change = shown.side.type === "commit" ? shown.side.oid : null;
		const pressed = await this.#histories.press(shown);
		if (pressed.status === "refused") return { state: pressed, change };

		return {
			state: {
				status: "pressed",
				steps: pressed.steps,
				starts: pressed.starts.map(startScope),
			},
			change,
		};
	}
}

interface Reached {
	readonly state: PressState;
	readonly change: string | null;
}

function changeShown(starts: readonly FileStart[]): string | null {
	return starts.length === 1 ? starts[0].change : null;
}

/** The history a press lists from `start`: the block of lines the start holds,
 *  or the whole file there. */
function startScope(start: PressStart): HistoryScope {
	const file = { commit: start.commit, path: start.path };
	if (start.lines === null) return file;

	return { ...file, lines: start.lines };
}

function sameTarget(a: PressTarget, b: PressTarget): boolean {
	if (!sameShownFile(a.shown, b.shown)) return false;
	if (a.kind === "file" || b.kind === "file") return a.kind === b.kind;

	return (
		a.shown.lines.first === b.shown.lines.first &&
		a.shown.lines.last === b.shown.lines.last &&
		a.shown.shownId === b.shown.shownId &&
		a.shown.ignoreWhitespace === b.shown.ignoreWhitespace
	);
}

function sameShownFile(a: ShownFile, b: ShownFile): boolean {
	const aOid = a.side.type === "commit" ? a.side.oid : null;
	const bOid = b.side.type === "commit" ? b.side.oid : null;

	return a.side.type === b.side.type && aOid === bOid && a.path === b.path;
}
