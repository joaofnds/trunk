/**
 * Standing performance instrumentation. Off unless something calls
 * `enablePerf`, so a release build and the test suite carry a boolean check per
 * measurement and nothing else.
 *
 * Samples are buffered in memory and written out in batches, because the point
 * is to measure the app rather than the act of measuring it. Nothing here
 * aggregates: the raw durations go to disk and `scripts/perf-report.ts` turns
 * them into distributions, so a better statistic never needs a new run.
 */

import type { Scheduler } from "./scheduler.js";

export type SampleKind = "span" | "frame-gap";

/** Dimensions of one measurement: the file it was about, how many rows it
 *  built. A duration alone says which operation is slow and never on what
 *  input. */
export type Attrs = Record<string, string | number>;

export interface PerfSample {
	readonly name: string;
	readonly ms: number;
	readonly kind: SampleKind;
	/** Wall clock at the end of the measurement, for correlating with a session. */
	readonly at: number;
	readonly attrs?: Attrs;
}

/** Handed to a span's body so it can name what the measurement was about,
 *  including facts only known once the work is done. */
export interface Observation {
	attr(key: string, value: string | number): void;
}

export interface PerfSink {
	write(lines: readonly string[]): Promise<void>;
}

interface PerfOptions {
	readonly sink: PerfSink;
	readonly scheduler: Scheduler;
	/** Buffered samples that force a write before the interval comes round. */
	readonly batchSize?: number;
}

const DEFAULT_BATCH = 256;

interface OpenSpan extends Observation {
	readonly name: string;
	close(): void;
}

/** What one stretch with instrumentation on measured and has not written yet. */
class Recording {
	private readonly openSpans = new Set<OpenSpan>();
	private buffer: PerfSample[] = [];

	constructor(private readonly options: PerfOptions) {}

	open(name: string): OpenSpan {
		const startedMs = this.options.scheduler.currentTimeMs();
		const attrs: Attrs = {};
		const opened: OpenSpan = {
			name,
			attr: (key, value) => {
				attrs[key] = value;
			},
			close: () => {
				this.openSpans.delete(opened);
				const ms = this.options.scheduler.currentTimeMs() - startedMs;
				this.addSpan(name, ms, attrs);
			},
		};
		this.openSpans.add(opened);

		return opened;
	}

	addSpan(name: string, ms: number, attrs: Attrs): void {
		const about = Object.keys(attrs).length > 0 ? { attrs } : {};
		this.add({ name, ms, kind: "span", at: this.now(), ...about });
	}

	addFrameGap(ms: number): void {
		const name = [...this.openSpans].at(-1)?.name ?? "idle";
		this.add({ name, ms, kind: "frame-gap", at: this.now() });
	}

	async flush(): Promise<void> {
		if (this.buffer.length === 0) return;

		const batch = this.buffer;
		this.buffer = [];

		await this.options.sink.write(batch.map((it) => JSON.stringify(it)));
	}

	private now(): number {
		return this.options.scheduler.wallTimeMs();
	}

	private add(sample: PerfSample): void {
		this.buffer.push(sample);

		const { batchSize = DEFAULT_BATCH } = this.options;
		if (this.buffer.length >= batchSize) void this.flush();
	}
}

let recording: Recording | null = null;

export function perfEnabled(): boolean {
	return recording !== null;
}

export function enablePerf(options: PerfOptions): void {
	recording = new Recording(options);
}

export function disablePerf(): void {
	recording = null;
}

export function record(name: string, ms: number, attrs: Attrs = {}): void {
	recording?.addSpan(name, ms, attrs);
}

/** A frame gap belongs to whatever the app was doing when it stalled, so it is
 *  filed under the innermost open span. Spans that overlap across an await
 *  attribute to the most recently opened one, which is a naming approximation,
 *  never a timing one. */
export function recordFrameGap(ms: number): void {
	recording?.addFrameGap(ms);
}

const NO_OBSERVATION: Observation = { attr: () => {} };

/** The synchronous half of `span`, for a computation that has to return its
 *  value directly, such as a derived value or a render pass. */
export function measure<T>(
	name: string,
	fn: (observation: Observation) => T,
): T {
	if (!recording) return fn(NO_OBSERVATION);

	const opened = recording.open(name);
	try {
		return fn(opened);
	} finally {
		opened.close();
	}
}

export async function span<T>(
	name: string,
	fn: (observation: Observation) => T | Promise<T>,
): Promise<T> {
	if (!recording) return await fn(NO_OBSERVATION);

	const opened = recording.open(name);
	try {
		return await fn(opened);
	} finally {
		opened.close();
	}
}

export async function flushPerf(): Promise<void> {
	await recording?.flush();
}
