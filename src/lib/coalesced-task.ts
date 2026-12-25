import type { Scheduler } from "./scheduler.js";

export const REPO_CHANGE_DELAY_MS = 200;

interface Waiter {
	readonly resolve: () => void;
	readonly reject: (reason: unknown) => void;
}

/**
 * Bounds an asynchronous reader to one active run and one pending rerun.
 * Invalidations are edge-triggered: the first after a quiet spell starts the
 * reader at once, and a burst keeps the deadline the delay sets after each run
 * instead of postponing it until the producer becomes quiet.
 */
export class CoalescedTask {
	#scheduled: number | null = null;
	#finishedAt: number | null = null;
	#running = false;
	#rerunPending = false;
	#disposed = false;
	#waiting: Waiter[] = [];
	#served: Waiter[] = [];

	constructor(
		private readonly scheduler: Scheduler,
		private readonly work: () => Promise<void>,
		private readonly onerror = (error: unknown) =>
			console.error("Coalesced task failed", error),
	) {}

	invalidate(): void {
		if (this.#disposed) return;

		this.#rerunPending = true;
		this.#schedule();
	}

	request(): void {
		if (this.#disposed) return;

		this.#rerunPending = true;
		this.#startNow();
	}

	run(): Promise<void> {
		if (this.#disposed) return Promise.resolve();

		this.#rerunPending = true;
		const completion = new Promise<void>((resolve, reject) => {
			this.#waiting.push({ resolve, reject });
		});
		this.#startNow();
		return completion;
	}

	dispose(): void {
		this.#disposed = true;
		this.#rerunPending = false;
		this.#unschedule();
		for (const waiter of [...this.#served, ...this.#waiting]) waiter.resolve();
		this.#served = [];
		this.#waiting = [];
	}

	#schedule(): void {
		if (this.#running || this.#scheduled !== null) return;

		const waitMs = this.#waitMs();
		if (waitMs <= 0) {
			void this.#start();
			return;
		}

		this.#scheduled = this.scheduler.setTimeout(() => {
			this.#scheduled = null;
			void this.#start();
		}, waitMs);
	}

	#waitMs(): number {
		if (this.#finishedAt === null) return 0;

		return (
			this.#finishedAt + REPO_CHANGE_DELAY_MS - this.scheduler.currentTimeMs()
		);
	}

	#unschedule(): void {
		if (this.#scheduled !== null) this.scheduler.clearTimeout(this.#scheduled);
		this.#scheduled = null;
	}

	#startNow(): void {
		if (this.#running) return;

		this.#unschedule();
		void this.#start();
	}

	async #start(): Promise<void> {
		this.#running = true;
		this.#rerunPending = false;
		this.#served = this.#waiting;
		this.#waiting = [];

		try {
			await this.work();
			for (const waiter of this.#served) waiter.resolve();
		} catch (error) {
			this.#fail(error);
		} finally {
			this.#served = [];
			this.#finishedAt = this.scheduler.currentTimeMs();
			this.#running = false;
			this.#continue();
		}
	}

	#fail(error: unknown): void {
		if (this.#served.length > 0) {
			for (const waiter of this.#served) waiter.reject(error);
		} else if (!this.#disposed) {
			this.onerror(error);
		}
	}

	#continue(): void {
		if (this.#waiting.length > 0) void this.#start();
		else if (this.#rerunPending) this.#schedule();
	}
}
