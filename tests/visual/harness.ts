import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Browser } from "playwright";
import { AppPage } from "./app-page.js";
import { mismatch } from "./baseline.js";
import { openBrowser } from "./browser.js";
import { type CaptureTest, NEVER_ABANDONED } from "./capture-test.js";
import { CAPTURES_AT_ONCE } from "./captures.js";
import { commitGraph } from "./commit-graph-driver.js";
import { buildFixtures, repositoriesIn } from "./fixture-builds.js";
import { closeAfterFailure, Opened } from "./opened.js";
import { PagePool } from "./page-pool.js";
import { pixelDifference } from "./pixel-difference.js";
import type { Scene } from "./scene.js";
import { PAGE } from "./server.js";

const GRAPH_CASES = [
	"graph-lanes",
	"graph-merges",
	"kitchen-sink",
	"stash-lanes",
];

const WARM_UP_REPOSITORY = "kitchen-sink";

const GRAPH_SHAPE: HarnessShape = {
	cases: GRAPH_CASES,
	pages: CAPTURES_AT_ONCE,
};

interface HarnessShape {
	readonly cases: readonly string[];
	readonly pages: number;
}

interface OpenPages {
	readonly browser: Browser;
	readonly pages: PagePool;
}

export interface ErrorOutput {
	write(text: string): void;
}

export class VisualHarness {
	private readonly reports: Promise<void>[] = [];

	private constructor(
		private readonly repos: string,
		private readonly browsing: OpenPages,
		private readonly opened: Opened,
		private readonly output: ErrorOutput,
	) {}

	static async setup(
		shape: HarnessShape,
		stopped: AbortSignal,
		output: ErrorOutput,
	): Promise<VisualHarness> {
		const opened = new Opened();
		try {
			return await VisualHarness.start(opened, shape, stopped, output);
		} catch (error) {
			return closeAfterFailure(opened, error);
		}
	}

	private static async start(
		opened: Opened,
		shape: HarnessShape,
		stopped: AbortSignal,
		output: ErrorOutput,
	): Promise<VisualHarness> {
		const repos = mkdtempSync(join(tmpdir(), "trunk-visual-"));
		opened.add(() => rmSync(repos, { recursive: true, force: true }));

		const [fixtures, browsing] = await Promise.allSettled([
			buildFixtures(repos, shape.cases, stopped),
			VisualHarness.openPages(opened, shape.pages, repos, stopped),
		]);
		stopped.throwIfAborted();
		if (fixtures.status === "rejected") throw fixtures.reason;

		if (browsing.status === "rejected") throw browsing.reason;

		return new VisualHarness(repos, browsing.value, opened, output);
	}

	private static async openPages(
		opened: Opened,
		count: number,
		repos: string,
		stopped: AbortSignal,
	): Promise<OpenPages> {
		const { browser, origin } = await openBrowser(opened);
		stopped.throwIfAborted();

		const url = new URL(PAGE, origin).href;
		const pages = await PagePool.open(count, async () => {
			const page = await AppPage.open(browser, url, repos);
			opened.add(() => page.close());

			return page;
		});

		return { browser, pages };
	}

	/** Each page takes its first capture here, and the tests take only later
	 *  ones, which cost less (docs/visual-regression.md). A capture that fails here
	 *  is taken again by its repository's own test, which reports the failure. */
	async warmUp(): Promise<void> {
		const pages = await this.browsing.pages.idlePages();
		await Promise.allSettled(
			pages.map(async (page) => {
				const graph = await commitGraph(WARM_UP_REPOSITORY)(
					page,
					NEVER_ABANDONED,
				);
				await graph.capture();
			}),
		);
	}

	graphRepositories(): string[] {
		return GRAPH_CASES.flatMap((graphCase) =>
			repositoriesIn(this.repos, graphCase),
		).sort();
	}

	/** Opens `scene` on a page of its own and runs `act` with what drives it.
	 *
	 *  vitest drops whatever a test throws after its timeout, so the step it was on
	 *  and what the page showed go to the error output. The note records what the
	 *  page was still owed when vitest abandoned the test. The page then closes,
	 *  which ends a step no signal reaches, and the next test gets a new one. */
	async open<S, T>(
		test: CaptureTest,
		scene: Scene<S>,
		act: (driver: S) => Promise<T>,
	): Promise<T> {
		const page = await this.browsing.pages.borrow();
		if (test.signal.aborted) {
			this.browsing.pages.giveBack(page);
			throw test.signal.reason;
		}

		const abandon = () => {
			this.reports.push(this.sayWhatItShowed(page).then(() => page.close()));
			this.browsing.pages.replaceBorrowed();
			void test.annotate(
				`what the page was owed when the test was abandoned:\n${page.describeOwed()}`,
				"error",
			);
		};
		test.signal.addEventListener("abort", abandon, { once: true });

		try {
			await page.resetWindow();
			return await act(await scene(page, test.signal));
		} catch (error) {
			if (test.signal.aborted) this.sayWhereItStopped(error);
			throw error;
		} finally {
			test.signal.removeEventListener("abort", abandon);
			if (!test.signal.aborted) this.browsing.pages.giveBack(page);
		}
	}

	mismatch(name: string, capture: Buffer): Promise<string | null> {
		return mismatch(name, capture, (baseline, actual) =>
			pixelDifference(this.browsing.browser, baseline, actual),
		);
	}

	/** Closing a page first would lose what an abandoned test's page shows. */
	async teardown(): Promise<void> {
		await Promise.all(this.reports);
		await this.browsing.pages.settled();
		await this.opened.close();
	}

	private sayWhereItStopped(error: unknown): void {
		const step = error instanceof Error ? error.stack : String(error);
		this.output.write(`the test was abandoned at:\n${step}\n`);
	}

	private async sayWhatItShowed(page: AppPage): Promise<void> {
		const shown = await page.describeShown();
		this.output.write(`the abandoned test's page showed:\n${shown}\n`);
	}
}

/**
 * One suite's visual harness, from its start before the tests to its teardown
 * after them. vitest gives up on a hook at its timeout without telling the
 * hook, so the teardown stops a start still under way, whose fixture builds
 * would otherwise run on and leave their repositories behind.
 */
export class SuiteHarness {
	private readonly stopping = new AbortController();
	private started: Promise<VisualHarness | undefined> =
		Promise.resolve(undefined);

	constructor(private readonly output: ErrorOutput) {}

	start(shape: HarnessShape = GRAPH_SHAPE): Promise<VisualHarness> {
		const starting = VisualHarness.setup(
			shape,
			this.stopping.signal,
			this.output,
		);
		this.started = starting.catch((error: unknown) => this.failedStart(error));

		return starting;
	}

	async teardown(): Promise<void> {
		this.stopping.abort();
		const harness = await this.started;
		await harness?.teardown();
	}

	/** Before the stop, a failed start fails the suite's beforeAll. After it,
	 *  vitest no longer awaits the start, so a failure other than the stop
	 *  itself, a repository left undeleted, fails the teardown instead. */
	private failedStart(error: unknown): undefined {
		const stop = this.stopping.signal;
		if (stop.aborted && error !== stop.reason) throw error;

		return undefined;
	}
}
