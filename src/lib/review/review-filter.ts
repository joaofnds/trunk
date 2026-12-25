import {
	SETTLED_THREAD_STATES,
	THREAD_STATES,
	type Thread,
	type ThreadState,
} from "../command-replies.js";

/** Which review threads show: those in one of `states`, and a stale one only
 *  while `stale` is on. */
export interface ThreadFilter {
	readonly states: readonly ThreadState[];
	readonly stale: boolean;
}

/** `"none"` hides every thread and leaves the review's actions working. */
export type ReviewFilter = ThreadFilter | "none";

export type ReviewTone = "open" | "addressed" | "done" | "dismissed" | "stale";

/** How many counted threads fall in each tone. */
export type ReviewTally = Partial<Record<ReviewTone, number>>;

export const ALL_THREADS: ThreadFilter = { states: THREAD_STATES, stale: true };

export function isSettled(state: ThreadState): boolean {
	return SETTLED_THREAD_STATES.includes(state);
}

export type ThreadPreset = "all" | "needs" | "settled";

/** The review panel's one-press filters, each showing its states and the
 * stale threads among them. */
export const THREAD_PRESETS: readonly {
	id: ThreadPreset;
	label: string;
	filter: ThreadFilter;
}[] = [
	{ id: "all", label: "All", filter: ALL_THREADS },
	{
		id: "needs",
		label: "Needs me",
		filter: {
			states: THREAD_STATES.filter((state) => !isSettled(state)),
			stale: true,
		},
	},
	{
		id: "settled",
		label: "Settled",
		filter: { states: SETTLED_THREAD_STATES, stale: true },
	},
];

/** The preset a filter shows exactly the threads of, if any. */
export function presetOf(filter: ReviewFilter): ThreadPreset | null {
	if (filter === "none" || !filter.stale) return null;
	const found = THREAD_PRESETS.find((preset) =>
		THREAD_STATES.every(
			(state) =>
				preset.filter.states.includes(state) === filter.states.includes(state),
		),
	);
	return found?.id ?? null;
}

/** The filter with `state` flipped, in the tally's order. Pressed while every
 * thread is hidden, it shows that state alone. */
export function toggleState(
	filter: ReviewFilter,
	state: ThreadState,
): ThreadFilter {
	if (filter === "none") return { states: [state], stale: true };

	const shown = filter.states.includes(state);
	return {
		states: THREAD_STATES.filter((candidate) =>
			candidate === state ? !shown : filter.states.includes(candidate),
		),
		stale: filter.stale,
	};
}

/** The filter with stale threads flipped. Pressed while every thread is
 * hidden, it turns stale threads on and no state. */
export function toggleStale(filter: ReviewFilter): ThreadFilter {
	if (filter === "none") return { states: [], stale: true };
	return { states: filter.states, stale: !filter.stale };
}

export function threadMatchesFilter(
	thread: Thread,
	filter: ReviewFilter,
): boolean {
	if (filter === "none") return false;
	return (
		filter.states.includes(thread.state) && (filter.stale || !thread.stale)
	);
}

/** The threads that receive a count pill for a filter. While every thread
 * shows, only unresolved work counts; a narrower filter counts what it shows. */
export function badgeToneForThread(
	thread: Thread,
	filter: ReviewFilter,
): ReviewTone | null {
	if (!threadMatchesFilter(thread, filter)) return null;
	if (presetOf(filter) !== "all") return thread.state;
	return isSettled(thread.state) ? null : thread.state;
}

export function filterThreads(
	threads: readonly Thread[],
	filter: ReviewFilter,
): Thread[] {
	return threads.filter((thread) => threadMatchesFilter(thread, filter));
}

/** The threads that receive a count pill for a filter, counted by tone. */
export function tallyBadgeThreads(
	threads: readonly Thread[],
	filter: ReviewFilter,
): ReviewTally {
	let tally: ReviewTally = {};
	for (const thread of threads) {
		const tone = badgeToneForThread(thread, filter);
		if (tone !== null) tally = tallyWith(tally, tone);
	}
	return tally;
}

/** Most urgent first. */
const REVIEW_TONE_ORDER: readonly ReviewTone[] = [
	"open",
	"addressed",
	"stale",
	"done",
	"dismissed",
];

/** A tally with one more thread counted in `tone`. */
export function tallyWith(
	tally: ReviewTally | undefined,
	tone: ReviewTone,
): ReviewTally {
	return { ...tally, [tone]: (tally?.[tone] ?? 0) + 1 };
}

/** Two tallies summed tone by tone. */
export function sumTallies(
	left: ReviewTally | null | undefined,
	right: ReviewTally | null | undefined,
): ReviewTally {
	const sum: ReviewTally = { ...left };
	for (const tone of REVIEW_TONE_ORDER) {
		const add = right?.[tone] ?? 0;
		if (add > 0) sum[tone] = (sum[tone] ?? 0) + add;
	}
	return sum;
}

/** A tally's tones that hold a thread, most urgent first, with their counts. */
export function tallyEntries(
	tally: ReviewTally | null | undefined,
): { tone: ReviewTone; count: number }[] {
	return REVIEW_TONE_ORDER.flatMap((tone) => {
		const count = tally?.[tone] ?? 0;
		return count > 0 ? [{ tone, count }] : [];
	});
}

/** How many threads a tally counts, in every tone. */
export function tallyTotal(tally: ReviewTally | null | undefined): number {
	return tallyEntries(tally).reduce((total, { count }) => total + count, 0);
}

/** What one badge says of `threads`: how many it counts, in the most urgent
 *  tone among them. */
export function badgeFor(
	threads: readonly Thread[],
	filter: ReviewFilter,
): { readonly count: number; readonly tone: ReviewTone | null } {
	const tally = tallyBadgeThreads(threads, filter);

	return {
		count: tallyTotal(tally),
		tone: tallyEntries(tally)[0]?.tone ?? null,
	};
}

/** The spoken breakdown of a badge that displays more than one state. */
export function tallyBreakdown(
	entries: ReturnType<typeof tallyEntries>,
): string {
	if (entries.length < 2) return "";
	const counts = entries.map(({ count, tone }) => `${count} ${tone}`);
	return `${counts.slice(0, -1).join(", ")} and ${counts.at(-1)}`;
}

/** The state a gutter draws for several threads at once: the most urgent. */
export function mostUrgentTone(threads: readonly Thread[]): ReviewTone | null {
	const states = new Set<ReviewTone>(threads.map(({ state }) => state));

	return REVIEW_TONE_ORDER.find((tone) => states.has(tone)) ?? null;
}

/** The colour a state's tone draws in, for a stylesheet that reads `--thread-tone`. */
export function threadToneColor(tone: ReviewTone): string {
	return `var(--color-thread-${tone})`;
}
