import {
	SETTLED_THREAD_STATES,
	THREAD_STATES,
	type Thread,
	type ThreadState,
} from "../command-replies.js";
import { plural } from "../plural.js";

export interface ThreadFilter {
	readonly states: readonly ThreadState[];
	readonly stale: boolean;
}

/** `"none"` hides every thread and leaves the review's actions working. */
export type ReviewFilter = ThreadFilter | "none";

export type ReviewTone = "open" | "addressed" | "done" | "dismissed" | "stale";

export type ReviewTally = Partial<Record<ReviewTone, number>>;

export const ALL_THREADS: ThreadFilter = { states: THREAD_STATES, stale: true };

export function isSettled(state: ThreadState): boolean {
	return SETTLED_THREAD_STATES.includes(state);
}

export type ThreadPreset = "all" | "needs" | "settled";

export const THREAD_PRESETS: readonly {
	id: ThreadPreset;
	label: string;
	filter: ThreadFilter;
}[] = [
	{ id: "all", label: "All", filter: ALL_THREADS },
	{
		id: "needs",
		label: "Needs Me",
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

export function tallyWith(
	tally: ReviewTally | undefined,
	tone: ReviewTone,
): ReviewTally {
	return { ...tally, [tone]: (tally?.[tone] ?? 0) + 1 };
}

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

export function tallyEntries(
	tally: ReviewTally | null | undefined,
): { tone: ReviewTone; count: number }[] {
	return REVIEW_TONE_ORDER.flatMap((tone) => {
		const count = tally?.[tone] ?? 0;
		return count > 0 ? [{ tone, count }] : [];
	});
}

export function tallyTotal(tally: ReviewTally | null | undefined): number {
	return tallyEntries(tally).reduce((total, { count }) => total + count, 0);
}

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

export function tallyInWords(tally: ReviewTally, noun: string): string {
	const entries = tallyEntries(tally);
	const only = entries.length === 1 ? entries[0] : undefined;
	if (only) return plural(only.count, `${only.tone} ${noun}`);

	const total = plural(tallyTotal(tally), noun);
	const counts = entries.map(({ count, tone }) => `${count} ${tone}`);

	return `${total}, ${counts.slice(0, -1).join(", ")} and ${counts.at(-1)}`;
}

export function mostUrgentTone(threads: readonly Thread[]): ReviewTone | null {
	const states = new Set<ReviewTone>(threads.map(({ state }) => state));

	return REVIEW_TONE_ORDER.find((tone) => states.has(tone)) ?? null;
}

export function threadToneColor(tone: ReviewTone): string {
	return `var(--color-thread-${tone})`;
}
