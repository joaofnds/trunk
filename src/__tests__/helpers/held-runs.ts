import { setImmediate } from "node:timers/promises";
import type { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";

/** Work a test ends by hand, and the time each run of it began. */
export class HeldRuns {
	readonly startedAt: number[] = [];
	#current = Promise.withResolvers<void>();

	constructor(private readonly scheduler: FakeScheduler) {}

	readonly work = (): Promise<void> => {
		this.startedAt.push(this.scheduler.currentTimeMs());
		this.#current = Promise.withResolvers<void>();

		return this.#current.promise;
	};

	async finish(): Promise<void> {
		this.#current.resolve();
		await setImmediate();
	}

	async fail(error: Error): Promise<void> {
		this.#current.reject(error);
		await setImmediate();
	}
}
