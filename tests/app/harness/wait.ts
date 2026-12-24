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

/**
 * What the running application was still owed when a wait expired. The harness
 * installs one when it spawns a host and clears it on teardown, so the 265
 * `waitFor` call sites keep their two arguments and still get the evidence.
 */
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

/** Registers the source the next timeout reports from, or clears it. */
export function describeTimeout(source: TimeoutDescriber | null): void {
	describeHost = source;
}

/** Lets eventual-state waits advance the application's injected virtual clock. */
export function driveWaitsWith(source: WaitDriver | null): void {
	driveApplication = source;
}

/**
 * Ends every wait still going, and names what each waited for. Vitest reports a
 * test that ran out of time and leaves its body running, so without this the
 * body goes on to press buttons in the next test's window, which then fails for
 * no reason of its own.
 */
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

/**
 * Resolves as soon as `condition` produces a value. Waiting on state rather
 * than on the clock is what keeps an event-following assertion off a fixed
 * sleep, and it returns the moment the state arrives instead of paying out a
 * whole quiet window.
 */
export async function waitFor<T>(
	description: string,
	condition: () => T | null,
	timeoutMs: number = TIMEOUT_MS,
): Promise<T> {
	const wait = new Wait(description);
	going.add(wait);
	try {
		return await poll(wait, condition, Date.now() + timeoutMs);
	} finally {
		going.delete(wait);
	}
}

async function poll<T>(
	wait: Wait,
	condition: () => T | null,
	deadline: number,
): Promise<T> {
	while (true) {
		wait.throwIfAbandoned();

		const value = condition();
		if (value !== null) return value;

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
