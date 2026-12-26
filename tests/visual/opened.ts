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

export async function closeAfterFailure(
	opened: Opened,
	error: unknown,
): Promise<never> {
	const failures = [error];
	try {
		await opened.close();
	} catch (closing) {
		failures.push(closing);
	}

	if (failures.length > 1) {
		throw new AggregateError(
			failures,
			"the visual harness did not start, and did not close",
		);
	}

	throw error;
}
