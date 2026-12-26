/** Runs work one piece at a time, in the order it was asked for. Work that
 *  fails lets the next piece run. */
export class WorkQueue {
	#last: Promise<unknown> = Promise.resolve();

	run<T>(work: () => Promise<T>): Promise<T> {
		const done = this.#last.then(work);
		this.#last = Promise.allSettled([done]);

		return done;
	}

	/** Settles once the work asked for so far has. */
	async settled(): Promise<void> {
		await this.#last;
	}
}

/** A queue for each key, so work on one never waits for work on another. */
export class WorkQueues {
	readonly #queues = new Map<string, WorkQueue>();

	run<T>(key: string, work: () => Promise<T>): Promise<T> {
		const queue = this.#queues.get(key) ?? new WorkQueue();
		this.#queues.set(key, queue);

		return queue.run(work);
	}

	async settled(key: string): Promise<void> {
		await this.#queues.get(key)?.settled();
	}
}
