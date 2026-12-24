/**
 * A wait for something the drive route (src/drive.ts) records outside the
 * page's DOM, such as a context menu or a folder picker, which a wait on DOM
 * changes would never see.
 */

import type { WaitLimit } from "./drive-wait-limit.js";

export class Signal {
	readonly #waiting = new Set<() => void>();

	constructor(private readonly limit: WaitLimit) {}

	/** Resolves at the next release, or rejects with `awaited` at the deadline. */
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

	/** Lets every current wait go. */
	release(): void {
		for (const release of [...this.#waiting]) release();
	}
}
