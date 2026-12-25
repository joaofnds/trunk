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

/** The cases whose repositories carry a commit graph worth a baseline. */
const GRAPH_CASES = [
	"graph-lanes",
	"graph-merges",
	"kitchen-sink",
	"stash-lanes",
];

/** The repository each page captures before the tests. It draws every kind of
 *  row the others do, so its capture runs whatever their first one would. */
const WARM_UP_REPOSITORY = "kitchen-sink";

const GRAPH_SHAPE: HarnessShape = {
	cases: GRAPH_CASES,
	pages: CAPTURES_AT_ONCE,
};

/** The fixture cases a harness builds and the pages it captures on at once. */
interface HarnessShape {
	readonly cases: readonly string[];
	readonly pages: number;
}

/**
 * The real application, served by Vite to Playwright's WebKit, reading
 * repositories built by the fixture crate through a real host. A few pages
 * capture at once, each borrowed by one capture at a time.
 */
export class VisualHarness {
	private readonly reports: Promise<void>[] = [];

	private constructor(
		private readonly repos: string,
		private readonly browser: Browser,
		private readonly pages: PagePool,
		private readonly opened: Opened,
	) {}

	/** A setup `stopped` before it finished closes what it had opened and
	 *  rejects. */
	static async setup(
		shape: HarnessShape,
		stopped: AbortSignal,
	): Promise<VisualHarness> {
		const opened = new Opened();
		try {
			return await VisualHarness.start(opened, shape, stopped);
		} catch (error) {
			return closeAfterFailure(opened, error);
		}
	}

	/** The fixture build takes longest, so the pages open and load the app beside it. */
	private static async start(
		opened: Opened,
		shape: HarnessShape,
		stopped: AbortSignal,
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

		const { browser, pages } = browsing.value;
		return new VisualHarness(repos, browser, pages, opened);
	}

	private static async openPages(
		opened: Opened,
		count: number,
		repos: string,
		stopped: AbortSignal,
	): Promise<{ browser: Browser; pages: PagePool }> {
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
		const pages = await this.pages.idlePages();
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

	/** Every repository the graph cases built, as `case/repository`, or as the
	 *  case alone where the case is one repository. */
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
		const page = await this.pages.borrow();
		if (test.signal.aborted) {
			this.pages.giveBack(page);
			throw test.signal.reason;
		}

		const abandon = () => {
			this.reports.push(sayWhatItShowed(page).then(() => page.close()));
			this.pages.replaceBorrowed();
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
			if (test.signal.aborted) sayWhereItStopped(error);
			throw error;
		} finally {
			test.signal.removeEventListener("abort", abandon);
			if (!test.signal.aborted) this.pages.giveBack(page);
		}
	}

	/** Why `capture` does not match the baseline called `name`, or nothing when it
	 *  does. */
	mismatch(name: string, capture: Buffer): Promise<string | null> {
		return mismatch(name, capture, (baseline, actual) =>
			pixelDifference(this.browser, baseline, actual),
		);
	}

	/** Closing a page first would lose what an abandoned test's page shows. */
	async teardown(): Promise<void> {
		await Promise.all(this.reports);
		await this.pages.settled();
		await this.opened.close();
	}
}

function sayWhereItStopped(error: unknown): void {
	const step = error instanceof Error ? error.stack : String(error);
	process.stderr.write(`the test was abandoned at:\n${step}\n`);
}

async function sayWhatItShowed(page: AppPage): Promise<void> {
	const shown = await page.describeShown();
	process.stderr.write(`the abandoned test's page showed:\n${shown}\n`);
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

	/** The graph cases by default. A suite that captures fewer repositories
	 *  builds only the cases it reads and opens fewer pages. */
	start(shape: HarnessShape = GRAPH_SHAPE): Promise<VisualHarness> {
		const starting = VisualHarness.setup(shape, this.stopping.signal);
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
