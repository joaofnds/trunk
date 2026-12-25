import { appendToList } from "./append-to-list.js";
import type { PerfSample, SampleKind } from "./perf.js";

export interface Summary {
	readonly count: number;
	readonly mean: number;
	readonly min: number;
	readonly p50: number;
	readonly p90: number;
	readonly p95: number;
	readonly p99: number;
	readonly max: number;
}

export function summarize(samples: readonly number[]): Summary {
	if (samples.length === 0) {
		throw new Error("cannot summarize: no samples");
	}

	const sorted = samples.toSorted((a, b) => a - b);
	const total = sorted.reduce((sum, value) => sum + value, 0);

	return {
		count: sorted.length,
		mean: total / sorted.length,
		min: sorted[0],
		p50: percentile(sorted, 50),
		p90: percentile(sorted, 90),
		p95: percentile(sorted, 95),
		p99: percentile(sorted, 99),
		max: sorted[sorted.length - 1],
	};
}

/** Nearest rank: the smallest value at or above which `p` percent of the samples
 *  fall. No interpolation, so every reported number is one the app actually
 *  measured. */
function percentile(sorted: readonly number[], p: number): number {
	const rank = Math.ceil((p / 100) * sorted.length);

	return sorted[Math.min(sorted.length - 1, Math.max(0, rank - 1))];
}

interface PerfGroup {
	readonly name: string;
	readonly kind: SampleKind;
	/** Milliseconds this operation accounted for across the session. */
	readonly total: number;
	readonly summary: Summary;
}

export function groupSamples(samples: readonly PerfSample[]): PerfGroup[] {
	const byOperation = new Map<string, PerfSample[]>();
	for (const sample of samples) {
		appendToList(byOperation, `${sample.kind}\u0000${sample.name}`, sample);
	}

	return Array.from(byOperation.values())
		.map((taken) => {
			const { name, kind } = taken[0];
			const ms = taken.map((sample) => sample.ms);
			const total = ms.reduce((sum, value) => sum + value, 0);

			return { name, kind, total, summary: summarize(ms) };
		})
		.sort((a, b) => b.total - a.total);
}
