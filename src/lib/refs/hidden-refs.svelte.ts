import { onDestroy } from "svelte";
import type { RefVisibility } from "../command-arguments.js";
import type { GraphResponse, StashEntry } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke, trackPending } from "../invoke.js";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import { WorkQueues } from "../work-queue.js";
import {
	EVERYTHING_VISIBLE,
	type GroupState,
	groupState,
	hideableNames,
	sameVisibility,
	withHidden,
} from "./ref-visibility.js";
import {
	getRefVisibility,
	savedRefVisibilitySettled,
	setRefVisibility,
} from "./saved-ref-visibility.js";
import type { ListedRef } from "./shown-ref.js";

interface HiddenRefsView {
	readonly listening: boolean;
	readonly loadedRows: () => number;
	readonly onlaidout: (graph: GraphResponse) => void;
}

type Edit = (current: RefVisibility) => RefVisibility;

/** A sidebar that closes leaves its changes running here, and the next one on the
 *  same repository starts after them. */
const changes = new WorkQueues();

/** Settles once every change to what this repository hides is laid out and saved. */
export async function hiddenRefsSettled(repoPath: string): Promise<void> {
	await changes.settled(repoPath);
	await savedRefVisibilitySettled(repoPath);
}

export class HiddenRefs {
	readonly #path: string;
	readonly #view: HiddenRefsView;
	readonly #saved: LoadedPreference<RefVisibility>;
	readonly #refs = $derived.by(() => new Set(this.#saved.value.hiddenRefs));
	readonly #stashes = $derived.by(
		() => new Set(this.#saved.value.hiddenStashes),
	);
	#laidOut = EVERYTHING_VISIBLE;
	#known = $state(false);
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
		this.#saved = new LoadedPreference(
			{
				unsaved: EVERYTHING_VISIBLE,
				read: () => this.#restore(listeningOrClosed),
				save: (visibility) => setRefVisibility(path, visibility),
			},
			"which refs are hidden",
		);
		void this.#inTurn(async () => {
			await this.#saved.load();
			this.#known = true;
		});
	}

	/** Whether the stored set is laid out, or could not be. The graph's first page
	 *  waits for this, so it never shows a hidden ref first. */
	get known(): boolean {
		return this.#known;
	}

	isHidden({ refName, isHead }: ListedRef): boolean {
		return !isHead && this.#refs.has(refName);
	}

	stateOf(refs: readonly ListedRef[]): GroupState {
		return groupState(this.#refs, hideableNames(refs));
	}

	toggle(refs: readonly ListedRef[]): void {
		const hidden = this.stateOf(refs) !== "all";
		const names = hideableNames(refs);

		this.#change((current) => ({
			...current,
			hiddenRefs: withHidden(current.hiddenRefs, { members: names, hidden }),
		}));
	}

	isStashHidden({ oid }: StashEntry): boolean {
		return this.#stashes.has(oid);
	}

	stateOfStashes(stashes: readonly StashEntry[]): GroupState {
		return groupState(this.#stashes, oidsOf(stashes));
	}

	toggleStashes(stashes: readonly StashEntry[]): void {
		const hidden = this.stateOfStashes(stashes) !== "all";
		const oids = oidsOf(stashes);

		this.#change((current) => ({
			...current,
			hiddenStashes: withHidden(current.hiddenStashes, {
				members: oids,
				hidden,
			}),
		}));
	}

	#change(edit: Edit): void {
		this.#saved.change(edit);

		// Closing the tab waits for these before it replaces the backend session.
		void trackPending(this.#inTurn(() => this.#apply()));
	}

	#inTurn(work: () => Promise<void>): Promise<void> {
		return changes
			.run(this.#path, work)
			.catch((error: unknown) =>
				console.error("Changing the hidden refs failed", error),
			);
	}

	/** A stored set that could not be laid out counts as unread, so the next
	 *  change lays it out before it is saved over. */
	async #restore(listeningOrClosed: Promise<void>): Promise<RefVisibility> {
		const stored = await getRefVisibility(this.#path);
		if (sameVisibility(stored, this.#laidOut)) return stored;

		await listeningOrClosed;
		if (this.#closed) return stored;

		await this.#layOut(stored).catch((e) => {
			if (!this.#closed) throw e;
		});
		return stored;
	}

	async #apply(): Promise<void> {
		const restored = await this.#saved.load();
		if (!restored) {
			this.#saved.takeBack(this.#laidOut);
			return;
		}

		const next = this.#saved.value;
		if (!sameVisibility(next, this.#laidOut)) {
			await this.#layOut(next).catch((e) => this.#takeBack(next, e));
		}

		void trackPending(this.#saved.keep());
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

	#takeBack(refused: RefVisibility, reason: unknown): void {
		if (this.#saved.value !== refused) return;

		this.#saved.takeBack(this.#laidOut);
		if (!this.#closed) {
			reportErrorToast(reason, "Could not change which refs are hidden");
		}
	}
}

function oidsOf(stashes: readonly StashEntry[]): string[] {
	return stashes.map(({ oid }) => oid);
}
