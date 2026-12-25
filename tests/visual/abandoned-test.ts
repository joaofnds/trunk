import type { TestAnnotation } from "vitest";
import type { AppPage } from "./app-page.js";
import type { CaptureTest } from "./capture-test.js";

/** A test that ends when told to, as vitest ends one at its timeout, and keeps the
 *  notes left on it. */
export class AbandonedTest implements CaptureTest {
	readonly notes: string[] = [];
	private readonly timeout = new AbortController();

	/** Resolves once the test has been abandoned. */
	readonly ended = new Promise<void>((resolve) =>
		this.timeout.signal.addEventListener("abort", () => resolve()),
	);

	get signal(): AbortSignal {
		return this.timeout.signal;
	}

	annotate = async (message: string): Promise<TestAnnotation> => {
		this.notes.push(message);
		return { message, type: "error" };
	};

	abandon(): void {
		this.timeout.abort();
	}
}

/** Leaves the page waiting for a file its server never sends. */
export async function askForNever({ page }: AppPage): Promise<void> {
	await page.route("**/never-answered", () => {});
	const asked = page.waitForRequest("**/never-answered");
	await page.evaluate(() => {
		void fetch("/never-answered");
	});
	await asked;
}

/** Waits in the page for what never comes, as a step no signal reaches does. */
export async function waitForNever({
	page,
}: AppPage): Promise<() => Promise<void>> {
	return () => page.evaluate(() => new Promise<void>(() => {}));
}
