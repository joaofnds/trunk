import type { WaitLimit } from "./drive-wait-limit.js";

export class Signal {
	readonly #waiting = new Set<() => void>();

	constructor(private readonly limit: WaitLimit) {}

	next(awaited: string): Promise<void> {
		const { scheduler, deadlineMs } = this.limit;
		return new Promise((resolve, reject) => {
			const release = () => {
				scheduler.clearTimeout(timer);
				this.#waiting.delete(release);
				resolve();
			};
			const timer = scheduler.setTimeout(() => {
				this.#waiting.delete(release);
				reject(new Error(`no ${awaited} showed in ${deadlineMs}ms`));
			}, deadlineMs);
			this.#waiting.add(release);
		});
	}

	release(): void {
		for (const release of this.#waiting) release();
	}
}
