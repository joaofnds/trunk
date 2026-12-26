import type { TestAnnotation } from "vitest";
import type { AppPage } from "./app-page.js";
import type { CaptureTest } from "./capture-test.js";

export class AbandonedTest implements CaptureTest {
	readonly notes: string[] = [];
	private readonly timeout = new AbortController();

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

export function showHeading(text: string) {
	return async ({ page }: AppPage): Promise<void> => {
		await page.evaluate((heading) => {
			const shown = document.createElement("h1");
			shown.textContent = heading;
			document.body.replaceChildren(shown);
		}, text);
	};
}

export async function askForNever({ page }: AppPage): Promise<void> {
	await page.route("**/never-answered", () => {});
	const asked = page.waitForRequest("**/never-answered");
	await page.evaluate(() => {
		void fetch("/never-answered");
	});
	await asked;
}

export async function waitForNever({
	page,
}: AppPage): Promise<() => Promise<void>> {
	return () => page.evaluate(() => new Promise<void>(() => {}));
}
