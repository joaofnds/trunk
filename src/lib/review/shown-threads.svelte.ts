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
	/** The review on show. */
	reviewId(): ReviewId | null;
	threads(): Thread[];
	commits(): SessionCommit[];
	/** The branch checked out, or null while none is. */
	headBranch(): string | null;
	/** Which threads the app shows, on every surface that shows any. */
	filter(): ThreadFilter;
	onfilter(filter: ThreadFilter): void;
}

/** Which of a review's threads the panel shows, narrowed by their state, by
 *  text and by what is folded, and the order it shows them in. */
export class ShownThreads {
	/** The text typed to search the threads by, dropped with the review it
	 *  searched. */
	text = $derived.by(() => {
		void this.view.reviewId();
		return "";
	});
	readonly #query = $derived.by(() => this.text.trim().toLowerCase());
	readonly folds = new ReviewFolds({
		reviewId: () => this.view.reviewId(),
		query: () => this.#query,
	});

	/** The threads the text finds, whatever their state. */
	readonly #found: Thread[] = $derived.by(() => {
		const query = this.#query;
		const threads = this.view.threads();
		return query
			? threads.filter((thread) => mentions(thread, query))
			: threads;
	});

	/** The threads the filters let through, folded away or not. */
	readonly matching: Thread[] = $derived.by(() =>
		filterThreads(this.#found, this.view.filter()),
	);

	readonly #ids: ReadonlySet<ThreadId> = $derived.by(
		() => new Set(this.matching.map(({ id }) => id)),
	);

	readonly sections: ReviewSection[] = $derived.by(() =>
		reviewSections({
			threads: this.view.threads(),
			commits: this.view.commits(),
			headBranch: this.view.headBranch(),
		}),
	);

	/** The threads on the page, from the top down. */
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

	/** The threads a copy takes. Folding narrows it only during a search, where
	 *  it is how the reader picks among what was found. */
	readonly toCopy: readonly Thread[] = $derived.by(() =>
		this.searching ? this.inOrder : this.matching,
	);

	constructor(private readonly view: ShownThreadsView) {}

	/** The text the threads are searched by, or "" while they are not. */
	get query(): string {
		return this.#query;
	}

	get searching(): boolean {
		return this.#query !== "";
	}

	/** How many threads the filters keep off the page. */
	get hiddenCount(): number {
		return this.view.threads().length - this.matching.length;
	}

	/** The one-press filter in force, or null for any other. */
	get preset(): ThreadPreset | null {
		return presetOf(this.view.filter());
	}

	shows(thread: Thread): boolean {
		return this.#ids.has(thread.id);
	}

	/** How many of some threads the filters let through. */
	count(threads: readonly Thread[]): number {
		return threads.reduce((sum, thread) => sum + Number(this.shows(thread)), 0);
	}

	/** Whether the filters leave nothing of a block of threads. A commit nobody
	 *  commented on yet stays for its Add note, except from a search. */
	hides(threads: readonly Thread[]): boolean {
		if (threads.length === 0) return this.searching;
		return !threads.some((thread) => this.shows(thread));
	}

	/** How many threads the text finds in any of some states. */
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

	/** Shows more: what the text hides first, then what the states hide. */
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

/** A file's own key, since one path can sit under several commits. */
function fileKey(group: ReviewGroup, file: ReviewFile): string {
	return `${group.key}:${file.path}`;
}

function mentions(thread: Thread, query: string): boolean {
	const path = threadLocation(thread)?.path ?? "";
	const texts = [thread.text, path, ...thread.replies.map(({ text }) => text)];
	return texts.some((text) => text.toLowerCase().includes(query));
}
