import type { ObservedScheduler } from "./observed-scheduler.js";

interface Start {
	readonly path: string | undefined;
	readonly afterMs: number;
}

export class HeldFetches {
	readonly started: string[] = [];
	private readonly completions: Array<() => void> = [];

	fetch = (path: string): Promise<void> => {
		this.started.push(path);
		return new Promise<void>((resolve) => this.completions.push(resolve));
	};

	/** Lets the next `count` fetches start when they are due, each finishing before the
	 *  next, and says how long after this call each one started. */
	async startNext(count: number, clock: ObservedScheduler): Promise<Start[]> {
		const from = clock.time;
		const starts: Start[] = [];
		for (let index = 0; index < count; index++) {
			clock.flush();
			starts.push({ path: this.started.at(-1), afterMs: clock.time - from });
			await this.finish(clock);
		}

		return starts;
	}

	async finish(clock: ObservedScheduler): Promise<void> {
		const complete = this.completions.shift();
		if (!complete) throw new Error("no fetch is awaiting completion");

		const armed = clock.whenArmed();
		complete();
		await armed;
	}
}
