import type {
	ReviewId,
	SessionCommit,
	Thread,
	ThreadId,
	ThreadState,
} from "../command-replies.js";
import type { ThreadFilter } from "../types.js";
import {
	ALL_THREADS,
	filterThreads,
	presetOf,
	type ThreadPreset,
	toggleStale,
	toggleState,
} from "./review-filter.js";
import { ReviewFolds } from "./review-folds.svelte.js";
import {
	type ReviewFile,
	type ReviewGroup,
	type ReviewSection,
	reviewSections,
} from "./review-sections.js";
import { threadLocation } from "./thread-location.js";

interface ShownThreadsView {
	reviewId(): ReviewId | null;
	threads(): readonly Thread[];
	commits(): readonly SessionCommit[];
	headBranch(): string | null;
	filter(): ThreadFilter;
	onfilter(filter: ThreadFilter): void;
}

export class ShownThreads {
	text = $derived.by(() => {
		void this.view.reviewId();
		return "";
	});
	readonly #query = $derived.by(() => this.text.trim().toLowerCase());
	readonly folds = new ReviewFolds({
		reviewId: () => this.view.reviewId(),
		query: () => this.#query,
	});

	readonly #found: readonly Thread[] = $derived.by(() => {
		const query = this.#query;
		const threads = this.view.threads();
		return query
			? threads.filter((thread) => mentions(thread, query))
			: threads;
	});

	readonly matching: readonly Thread[] = $derived.by(() =>
		filterThreads(this.#found, this.view.filter()),
	);

	readonly #ids: ReadonlySet<ThreadId> = $derived.by(
		() => new Set(this.matching.map(({ id }) => id)),
	);

	readonly sections: readonly ReviewSection[] = $derived.by(() =>
		reviewSections({
			threads: this.view.threads(),
			commits: this.view.commits(),
			headBranch: this.view.headBranch(),
		}),
	);

	readonly inOrder: readonly Thread[] = $derived.by(() =>
		this.sections
			.flatMap(({ groups }) => groups)
			.filter((group) => !this.isGroupFolded(group))
			.flatMap((group) => [
				...group.notes,
				...group.files
					.filter((file) => !this.isFileFolded(group, file))
					.flatMap(({ threads }) => threads),
			])
			.filter((thread) => this.shows(thread)),
	);

	/** Folding narrows a copy only during a search, where it is how the reader
	 *  picks among what was found. */
	readonly toCopy: readonly Thread[] = $derived.by(() =>
		this.searching ? this.inOrder : this.matching,
	);

	constructor(private readonly view: ShownThreadsView) {}

	get query(): string {
		return this.#query;
	}

	get searching(): boolean {
		return this.#query !== "";
	}

	get hiddenCount(): number {
		return this.view.threads().length - this.matching.length;
	}

	get preset(): ThreadPreset | null {
		return presetOf(this.view.filter());
	}

	shows(thread: Thread): boolean {
		return this.#ids.has(thread.id);
	}

	count(threads: readonly Thread[]): number {
		return threads.reduce((sum, thread) => sum + Number(this.shows(thread)), 0);
	}

	/** A commit nobody commented on yet stays for its Add note, except from a
	 *  search. */
	hides(threads: readonly Thread[]): boolean {
		if (threads.length === 0) return this.searching;
		return !threads.some((thread) => this.shows(thread));
	}

	countIn(states: readonly (ThreadState | "stale")[]): number {
		return this.#found.filter(
			({ state, stale }) =>
				states.includes(state) || (stale && states.includes("stale")),
		).length;
	}

	isStateShown(state: ThreadState | "stale"): boolean {
		const { states, stale } = this.view.filter();
		return state === "stale" ? stale : states.includes(state);
	}

	toggleState(state: ThreadState | "stale"): void {
		const filter = this.view.filter();
		this.view.onfilter(
			state === "stale" ? toggleStale(filter) : toggleState(filter, state),
		);
	}

	filterBy(filter: ThreadFilter): void {
		this.view.onfilter(filter);
	}

	showMore(): void {
		if (this.searching) this.text = "";
		else this.view.onfilter(ALL_THREADS);
	}

	isGroupFolded(group: ReviewGroup): boolean {
		return this.folds.isFolded(group.key, group.threads);
	}

	toggleGroup(group: ReviewGroup): void {
		this.folds.toggle(group.key, group.threads);
	}

	isFileFolded(group: ReviewGroup, file: ReviewFile): boolean {
		return this.folds.isFolded(fileKey(group, file), file.threads);
	}

	toggleFile(group: ReviewGroup, file: ReviewFile): void {
		this.folds.toggle(fileKey(group, file), file.threads);
	}
}

/** One path can sit under several commits. */
function fileKey(group: ReviewGroup, file: ReviewFile): string {
	return `${group.key}:${file.path}`;
}

function mentions(thread: Thread, query: string): boolean {
	const path = threadLocation(thread)?.path ?? "";
	const texts = [thread.text, path, ...thread.replies.map(({ text }) => text)];
	return texts.some((text) => text.toLowerCase().includes(query));
}
