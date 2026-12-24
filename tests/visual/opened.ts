/** What a run has started, closed newest first. Every closer runs even when an
 *  earlier one fails, since whatever it skipped would outlive the run. */
export class Opened {
	private readonly closers: (() => unknown)[] = [];

	add(close: () => unknown): void {
		this.closers.push(close);
	}

	async close(): Promise<void> {
		const failures: unknown[] = [];
		for (const close of this.closers.splice(0).reverse()) {
			try {
				await close();
			} catch (error) {
				failures.push(error);
			}
		}

		if (failures.length > 0) {
			throw new AggregateError(failures, "the visual harness did not close");
		}
	}
}

/** Closes what a failed setup had opened, and reports both faults when that fails too. */
export async function closeAfterFailure(
	opened: Opened,
	error: unknown,
): Promise<never> {
	try {
		await opened.close();
	} catch (closing) {
		throw new AggregateError(
			[error, closing],
			"the visual harness did not start, and did not close",
		);
	}
	throw error;
}
