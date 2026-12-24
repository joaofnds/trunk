import type { PerfSink } from "../../lib/perf.js";

export class FakePerfSink implements PerfSink {
	readonly batches: (readonly string[])[] = [];

	async write(lines: readonly string[]): Promise<void> {
		this.batches.push(lines);
	}

	names(): string[] {
		return this.raw().map(({ name }) => name);
	}

	/** Without the wall clock, which differs on every run. */
	samples(): { name: string; ms: number; kind: string }[] {
		return this.raw().map(({ at: _at, ...rest }) => rest);
	}

	raw(): {
		name: string;
		ms: number;
		kind: string;
		at: number;
		attrs?: Record<string, string | number>;
	}[] {
		return this.batches.flat().map((line) => JSON.parse(line));
	}
}
