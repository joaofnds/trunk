const POLL_MS = 5;
const TIMEOUT_MS = 5_000;

const READING_A_TIMEOUT =
	"A wait reaches its deadline only when its state never arrived, so this is " +
	"a defect in the application or in what this test waits for, and a longer " +
	"deadline or a rerun will not fix it. The outstanding commands above tell " +
	"the two apart: a command with a large age means the host never answered, " +
	"and none outstanding means it answered and the frontend, or this test's " +
	"condition, did not see the reply. docs/application-harness.md, under " +
	"Writing a test, has the measurements behind this.";

export type NotYet = null | undefined | false;

type TimeoutDescriber = () => string;
type WaitDriver = (elapsedMs: number) => void;

let describeHost: TimeoutDescriber | null = null;
let driveApplication: WaitDriver | null = null;

class Wait {
	#abandoned = false;

	constructor(readonly description: string) {}

	abandon(): void {
		this.#abandoned = true;
	}

	throwIfAbandoned(): void {
		if (this.#abandoned) {
			throw new Error(`the test ended while waiting for ${this.description}`);
		}
	}
}

const going = new Set<Wait>();

export function describeTimeout(source: TimeoutDescriber | null): void {
	describeHost = source;
}

export function driveWaitsWith(source: WaitDriver | null): void {
	driveApplication = source;
}

/** Vitest reports a test that ran out of time and leaves its body running, so
 *  without this the body goes on to press buttons in the next test's window,
 *  which then fails for no reason of its own. */
export function abandonWaits(): string[] {
	const left = Array.from(going);
	for (const wait of left) wait.abandon();
	going.clear();

	return left.map((wait) => wait.description);
}

/** Never lets a failing diagnostic replace the failure being diagnosed. */
function diagnostics(): string {
	if (!describeHost) return "";

	try {
		return `\n\n${describeHost()}`;
	} catch (error) {
		return `\n\n(diagnostics failed: ${String(error)})`;
	}
}

/** Takes no deadline, since a test that sets one decides by a duration what the
 *  application has not done, and passes on a machine too slow to have done it. */
export function waitFor<T>(
	description: string,
	read: () => T | NotYet,
): Promise<T> {
	return waitUntil(Date.now() + TIMEOUT_MS, description, read);
}

/** What `waitFor` does once its deadline has passed, without the wait. */
export function waitPastDeadline(description: string): Promise<never> {
	return waitUntil<never>(0, description, () => null);
}

export async function waitForSome<T>(
	description: string,
	list: () => readonly T[],
): Promise<readonly T[]> {
	return waitFor(description, () => {
		const found = list();

		return found.length > 0 && found;
	});
}

export function isNotYet(value: unknown): value is NotYet {
	return value === null || value === undefined || value === false;
}

async function waitUntil<T>(
	deadline: number,
	description: string,
	read: () => T | NotYet,
): Promise<T> {
	const wait = new Wait(description);
	going.add(wait);
	try {
		return await poll(wait, read, deadline);
	} finally {
		going.delete(wait);
	}
}

async function poll<T>(
	wait: Wait,
	read: () => T | NotYet,
	deadline: number,
): Promise<T> {
	while (true) {
		wait.throwIfAbandoned();

		const value = read();
		if (!isNotYet(value)) return value;

		if (Date.now() > deadline) {
			throw new Error(
				`timed out waiting for ${wait.description}${diagnostics()}\n\n${READING_A_TIMEOUT}`,
			);
		}

		driveApplication?.(POLL_MS);
		await delay(POLL_MS);
	}
}

export function delay(ms: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, ms));
}
