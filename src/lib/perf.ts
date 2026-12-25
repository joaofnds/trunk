import type { Scheduler } from "./scheduler.js";

export type SampleKind = "span" | "frame-gap";

export type Attrs = Record<string, string | number>;

export interface PerfSample {
	readonly name: string;
	readonly ms: number;
	readonly kind: SampleKind;
	readonly at: number;
	readonly attrs?: Attrs;
}

export interface Observation {
	attr(key: string, value: string | number): void;
}

export interface PerfSink {
	write(lines: readonly string[]): Promise<void>;
}

interface PerfOptions {
	readonly sink: PerfSink;
	readonly scheduler: Scheduler;
}

const BATCH = 256;

interface OpenSpan extends Observation {
	readonly name: string;
	close(): void;
}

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
		const name = Array.from(this.openSpans).at(-1)?.name ?? "idle";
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

		if (this.buffer.length >= BATCH) void this.flush();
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
