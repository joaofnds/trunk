import { onDestroy } from "svelte";
import type { RefVisibility } from "../command-arguments.js";
import type { GraphResponse, StashEntry } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke, trackPending } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import {
	EVERYTHING_VISIBLE,
	type GroupState,
	groupState,
	hideableNames,
	sameVisibility,
	withHidden,
} from "./ref-visibility.js";
import { enqueueVisibility } from "./ref-visibility-jobs.js";
import { getRefVisibility, setRefVisibility } from "./saved-ref-visibility.js";
import type { ListedRef } from "./shown-ref.js";

interface HiddenRefsView {
	/** Whether the view hears the repository change. */
	readonly listening: boolean;
	/** How many rows the graph holds, so it is laid out again as deep. */
	readonly loadedRows: () => number;
	readonly onlaidout: (graph: GraphResponse) => void;
	/** Runs once the stored set is read and laid out, or could not be. */
	readonly onresolved: () => void;
}

type Edit = (current: RefVisibility) => RefVisibility;

/** What the user has hidden from a repository's graph, as its sidebar shows and
 *  changes it. */
export class HiddenRefs {
	readonly #path: string;
	readonly #view: HiddenRefsView;
	#chosen = $state.raw<RefVisibility>(EVERYTHING_VISIBLE);
	readonly #refs = $derived(new Set(this.#chosen.hiddenRefs));
	readonly #stashes = $derived(new Set(this.#chosen.hiddenStashes));
	/** What the graph was last laid out with. */
	#laidOut = EVERYTHING_VISIBLE;
	/** What the user changed before the stored set was read, to replay over it. */
	#early: Edit[] | null = [];
	#closed = false;

	constructor(path: string, view: HiddenRefsView) {
		this.#path = path;
		this.#view = view;

		// Laying out the stored set answers with the view's first graph, which
		// must be read after the listener that hears the next change.
		const listeningOrClosed = new Promise<void>((resolve) => {
			$effect(() => {
				if (view.listening) resolve();
			});
			onDestroy(() => {
				this.#closed = true;
				resolve();
			});
		});
		void enqueueVisibility(path, () => this.#restore(listeningOrClosed));
	}

	isHidden({ refName, isHead }: ListedRef): boolean {
		return !isHead && this.#refs.has(refName);
	}

	stateOf(refs: readonly ListedRef[]): GroupState {
		return groupState(this.#refs, hideableNames(refs));
	}

	/** Hides the refs, or shows them once all of them are hidden. */
	toggle(refs: readonly ListedRef[]): void {
		const hidden = this.stateOf(refs) !== "all";
		const names = hideableNames(refs);

		this.#change((current) => ({
			...current,
			hiddenRefs: withHidden(current.hiddenRefs, names, hidden),
		}));
	}

	isStashHidden({ oid }: StashEntry): boolean {
		return this.#stashes.has(oid);
	}

	stateOfStashes(stashes: readonly StashEntry[]): GroupState {
		return groupState(this.#stashes, oidsOf(stashes));
	}

	/** Hides the stashes, or shows them once all of them are hidden. */
	toggleStashes(stashes: readonly StashEntry[]): void {
		const hidden = this.stateOfStashes(stashes) !== "all";
		const oids = oidsOf(stashes);

		this.#change((current) => ({
			...current,
			hiddenStashes: withHidden(current.hiddenStashes, oids, hidden),
		}));
	}

	#change(edit: Edit): void {
		this.#chosen = edit(this.#chosen);
		this.#early?.push(edit);

		// Closing the tab waits for these before it replaces the backend session.
		void trackPending(enqueueVisibility(this.#path, () => this.#apply()));
	}

	async #restore(listeningOrClosed: Promise<void>): Promise<void> {
		try {
			const stored = await this.#readStored();
			if (sameVisibility(stored, this.#laidOut)) return;

			await listeningOrClosed;
			if (!this.#closed) await this.#layOutStored(stored);
		} catch {
			if (!this.#closed)
				showToast("Could not load which refs are hidden", "error");
		} finally {
			this.#early = null;
			// The graph's first page waits on this, a failure included.
			if (!this.#closed) this.#view.onresolved();
		}
	}

	async #readStored(): Promise<RefVisibility> {
		const stored = await getRefVisibility(this.#path);
		this.#chosen = (this.#early ?? []).reduce(
			(current, edit) => edit(current),
			stored,
		);
		this.#early = null;

		return stored;
	}

	async #layOutStored(stored: RefVisibility): Promise<void> {
		try {
			await this.#layOut(stored);
		} catch (e) {
			this.#takeBack(stored);
			throw e;
		}
	}

	/** Lays the graph out with the last choice, and keeps it for next time. */
	async #apply(): Promise<void> {
		const next = this.#chosen;
		if (!sameVisibility(next, this.#laidOut)) {
			try {
				await this.#layOut(next);
			} catch (e) {
				if (this.#takeBack(next) && !this.#closed)
					reportErrorToast(e, "Could not change which refs are hidden");
				return;
			}
		}

		void trackPending(this.#save(next));
	}

	async #layOut(next: RefVisibility): Promise<void> {
		const graph = await safeInvoke("set_ref_visibility", {
			path: this.#path,
			visibility: next,
			loaded: this.#closed ? 0 : this.#view.loadedRows(),
		});
		this.#laidOut = next;
		if (!this.#closed) this.#view.onlaidout(graph);
	}

	/** Goes back to what the graph shows, unless the user has chosen again since. */
	#takeBack(refused: RefVisibility): boolean {
		if (this.#chosen !== refused) return false;

		this.#chosen = this.#laidOut;
		return true;
	}

	async #save(visibility: RefVisibility): Promise<void> {
		try {
			await setRefVisibility(this.#path, visibility);
		} catch {
			showToast("Could not save which refs are hidden", "error");
		}
	}
}

function oidsOf(stashes: readonly StashEntry[]): string[] {
	return stashes.map(({ oid }) => oid);
}
