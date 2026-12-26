import type { OriginRefusal } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import type { ShownFile, ShownLines } from "../files/shown-file.js";
import { itemAt } from "../item-at.js";
import type {
	FileHistories,
	FileStart,
	HistoryScope,
	PressStart,
	PressStep,
} from "./file-history.js";

export type PressTarget =
	| { readonly kind: "lines"; readonly shown: ShownLines }
	| { readonly kind: "file"; readonly shown: ShownFile };

type PressState =
	| { readonly status: "pressing" }
	| { readonly status: "failed"; readonly message: string }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "pressed";
			readonly steps: readonly PressStep[];
			readonly starts: readonly HistoryScope[];
	  };

export interface Press {
	readonly target: PressTarget;
	readonly state: PressState;
	readonly localWorkChanges: number;
}

/** A press once answered, and the change the side pressed on shows, or null
 *  where that side shows no commit's. */
interface AnsweredPress {
	readonly press: Press;
	readonly change: string | null;
}

const FAILURES: Record<PressTarget["kind"], string> = {
	lines: "Could not follow these lines",
	file: "Could not read where the file's history starts",
};

export class HistoryPress {
	readonly #histories: FileHistories;
	#current = $state.raw<Press | null>(null);
	#localWorkChanges = $state(0);

	constructor(histories: FileHistories) {
		this.#histories = histories;
	}

	get current(): Press | null {
		return this.#current;
	}

	get starts(): readonly HistoryScope[] {
		const state = this.#current?.state;
		return state?.status === "pressed" ? state.starts : [];
	}

	get steps(): readonly PressStep[] {
		const state = this.#current?.state;
		return state?.status === "pressed" ? state.steps : [];
	}

	isOf(target: PressTarget): boolean {
		const press = this.#current;
		if (press === null || !sameTarget(press.target, target)) return false;

		return (
			press.target.shown.side.type === "commit" ||
			press.localWorkChanges === this.#localWorkChanges
		);
	}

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

	restore(press: Press | null): void {
		this.#current = press;
	}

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
	return starts.length === 1 ? itemAt(starts, 0).change : null;
}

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
