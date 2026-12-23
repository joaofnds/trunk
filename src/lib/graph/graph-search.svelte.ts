import { onDestroy, untrack } from "svelte";
import type { SearchResult } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import type { Scheduler } from "../scheduler.js";
import type { GraphPages } from "./graph-pages.svelte.js";

/** How long typing pauses before the search runs. */
export const TYPING_PAUSE_MS = 200;

interface SearchQuery {
	readonly path: string;
	readonly text: string;
	/** Whether the user is still where they were when they typed it, so the first
	 *  match may take them to it. */
	readonly wantsFirstMatch: () => boolean;
}

interface SearchRead {
	readonly query: SearchQuery;
	readonly revision: number;
}

interface SearchAnswer {
	readonly read: SearchRead;
	readonly results: readonly SearchResult[];
}

/** A Next or Previous pressed while the matches were being read again. */
interface PendingStep {
	readonly index: number;
	readonly isCurrent: () => boolean;
}

interface GraphSearchView {
	readonly repository: () => string;
	readonly pages: GraphPages;
	readonly tabActive: () => boolean;
	/** Whether the graph on screen is the newest one the backend reported. */
	readonly graphCurrent: () => boolean;
	/** Answers whether the user has gone elsewhere since this call. */
	readonly watchNavigation: () => () => boolean;
	/** Selects a match and scrolls to it for as long as it is still wanted. */
	readonly select: (oid: string, isWanted: () => boolean) => void;
}

const isGraphChanged = (error: unknown): boolean =>
	isTrunkError(error) && error.code === "graph_changed";

/** The search over the commits, its matches and the one the user is on. */
export class GraphSearch {
	#text = $state("");
	#query = $state.raw<SearchQuery>();
	/** The query once typing paused, given a new identity each time the tab comes
	 *  back so a scroll started before that stays cancelled. */
	#activation = $state.raw<{ readonly query: SearchQuery }>();
	#pending = $state.raw<SearchRead>();
	#answer = $state.raw<SearchAnswer>();
	#index = $state(0);
	#step: PendingStep | undefined;
	#mounted = true;

	readonly #lastAnswer = $derived.by(() =>
		this.#query?.path === this.view.repository() &&
		this.#answer?.read.query === this.#query
			? this.#answer
			: undefined,
	);
	readonly #inFront = $derived.by(
		() => this.view.tabActive() && this.view.graphCurrent(),
	);
	readonly #results = $derived.by(() =>
		this.#inFront &&
		this.#lastAnswer?.read.revision === this.view.pages.revision
			? this.#lastAnswer.results
			: undefined,
	);
	/** While the matches are read again, the old order only interprets Next and
	 *  Previous. Their target must appear in the new answer before it can select
	 *  or scroll. */
	readonly #steppable = $derived(
		this.#results ??
			(this.#pending && this.#inFront ? this.#lastAnswer?.results : undefined),
	);

	readonly matches: ReadonlySet<string> = $derived(
		new Set(this.#results?.map(({ oid }) => oid)),
	);
	readonly currentMatch = $derived(this.#results?.[this.#index]?.oid ?? null);
	readonly matchCount = $derived(this.#steppable?.length ?? 0);
	readonly searching = $derived(this.#results === undefined);

	constructor(
		private readonly scheduler: Scheduler,
		private readonly view: GraphSearchView,
	) {
		$effect(() => this.#activate());
		$effect(() => this.#read());
		onDestroy(() => {
			this.#mounted = false;
		});
	}

	get text(): string {
		return this.#text;
	}

	get index(): number {
		return this.#index;
	}

	type(text: string): void {
		this.#text = text;
		this.#answer = undefined;
		this.#index = 0;
		const trimmed = text.trim();
		this.#query = trimmed
			? {
					path: this.view.repository(),
					text: trimmed,
					wantsFirstMatch: this.view.watchNavigation(),
				}
			: undefined;
	}

	step(direction: -1 | 1): void {
		const count = this.matchCount;
		if (count === 0) return;

		const from = this.#step?.isCurrent() ? this.#step.index : this.#index;
		const index = (from + direction + count) % count;
		if (this.#results) {
			this.#index = index;
			this.#select(this.#results[index].oid);
		} else {
			this.#step = { index, isCurrent: this.view.watchNavigation() };
		}
	}

	#activate(): (() => void) | undefined {
		const query = this.#query;
		if (!this.view.tabActive() || !query) return;
		if (query.path !== this.view.repository()) return;

		const activate = () => {
			this.#activation = { query };
		};
		const timer = untrack(() => this.#lastAnswer)
			? undefined
			: this.scheduler.setTimeout(activate, TYPING_PAUSE_MS);
		if (timer === undefined) activate();

		return () => {
			if (timer !== undefined) this.scheduler.clearTimeout(timer);
			this.#activation = undefined;
			this.#step = undefined;
		};
	}

	#read(): (() => void) | undefined {
		const query = this.#activation?.query;
		const { ready, revision } = this.view.pages;
		if (!this.#inFront || !ready || !query || query !== this.#query) return;
		if (query.path !== this.view.repository()) return;
		if (untrack(() => this.#results !== undefined)) return;

		const read = { query, revision };
		this.#pending = read;
		void this.#ask(read);

		return () => {
			if (this.#pending === read) this.#pending = undefined;
		};
	}

	#isCurrent(read: SearchRead): boolean {
		return (
			this.#mounted &&
			this.#inFront &&
			this.#pending === read &&
			this.#query === read.query &&
			this.view.repository() === read.query.path &&
			this.view.pages.revision === read.revision
		);
	}

	async #ask(read: SearchRead): Promise<void> {
		let results: readonly SearchResult[];
		try {
			results = await safeInvoke("search_commits", {
				path: read.query.path,
				query: read.query.text,
				revision: read.revision,
			});
		} catch (error) {
			if (this.#isCurrent(read)) await this.#fail(read, error);
			return;
		}

		if (this.#isCurrent(read)) this.#show({ read, results });
	}

	/** A search the backend refused because the graph moved on runs again once the
	 *  graph has caught up. Where nothing newer arrived it is given up. */
	async #fail(read: SearchRead, error: unknown): Promise<void> {
		if (isGraphChanged(error)) {
			await this.view.pages.catchUp();
			if (!this.#isCurrent(read)) return;
		} else {
			reportErrorToast(error, "Could not search commits");
		}

		this.#pending = undefined;
		this.#step = undefined;
	}

	#show(answer: SearchAnswer): void {
		const previous = this.#lastAnswer;
		const step = this.#step?.isCurrent() ? this.#step.index : undefined;
		const placeOf = (index: number | undefined) => {
			const oid =
				index === undefined ? undefined : previous?.results[index]?.oid;
			return answer.results.findIndex((result) => result.oid === oid);
		};
		const stepped = placeOf(step);
		const kept = placeOf(this.#index);

		this.#pending = undefined;
		this.#step = undefined;
		this.#answer = answer;
		this.#index =
			[stepped, kept].find((index) => index >= 0) ??
			Math.max(0, Math.min(this.#index, answer.results.length - 1));

		const match = answer.results[this.#index];
		const goes =
			stepped >= 0 || (!previous && answer.read.query.wantsFirstMatch());
		if (match && goes) this.#select(match.oid);
	}

	#select(oid: string): void {
		const activation = this.#activation;
		const answer = this.#answer;

		this.view.select(
			oid,
			() =>
				this.#activation === activation &&
				this.#answer === answer &&
				this.currentMatch === oid,
		);
	}
}
