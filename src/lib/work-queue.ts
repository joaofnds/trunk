/** Runs work one piece at a time, in the order it was asked for. Work that
 *  fails lets the next piece run. */
export class WorkQueue {
	#last: Promise<unknown> = Promise.resolve();

	run<T>(work: () => Promise<T>): Promise<T> {
		const done = this.#last.then(work);
		this.#last = Promise.allSettled([done]);

		return done;
	}

	/** Settles once the work asked for so far has run. */
	settled(): Promise<unknown> {
		return this.#last;
	}
}
