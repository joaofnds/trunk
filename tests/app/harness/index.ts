import { mount, unmount } from "svelte";
import App from "../../../src/App.svelte";
import "../../../src/app.css";
import { dismissToasts } from "../../../src/__tests__/helpers/dismiss-toasts.js";
import { repoPanels } from "../../../src/components/repo/repo-panels.js";
import { startAppServices } from "../../../src/lib/app-services.js";
import { SCHEDULER } from "../../../src/lib/scheduler.js";
import { setPageFonts } from "../../../src/lib/settings/page-fonts.svelte.js";
import { AppDriver } from "../drivers/index.js";
import { FakeClipboard } from "../fakes/clipboard.js";
import { FakeDialog } from "../fakes/dialog.js";
import { FakeMenu } from "../fakes/menu.js";
import { FakeOpener } from "../fakes/opener.js";
import { FakePath } from "../fakes/path.js";
import { FakeScheduler } from "../fakes/scheduler.js";
import { FakeWebview } from "../fakes/webview.js";
import { FakeWindow } from "../fakes/window.js";
import { installDomPolyfills, restoreDomPolyfills } from "./dom.js";
import { HostClient, type RepoSpec } from "./host-client.js";
import { TauriInternals } from "./internals.js";
import type { ReachedAs } from "./tailnet.js";
import { abandonWaits, describeTimeout, driveWaitsWith } from "./wait.js";
import { describeWindow } from "./window-text.js";

export type { RepoSpec, SpecStep } from "./host-client.js";

export interface SetupOptions {
	repo?: RepoSpec;
	/** Routine workflows disable automatic checks; scheduling scenarios opt in. */
	fetchIntervalMs?: number;
	/** The scroll viewport's height, for a test that needs a list shorter than
	 *  its own content so it scrolls and culls. Defaults to a viewport tall
	 *  enough that nothing does. */
	viewportHeight?: number;
	/** Whether the application reaches other machines, as `HostOptions` says. */
	otherMachines?: boolean;
	/** Who the other machines say a connection comes from, as `HostOptions`
	 *  says. */
	reachedAs?: ReachedAs;
	/** The accounts a person signs in to on this machine, as `HostOptions`
	 *  says. */
	accounts?: readonly string[];
}

interface Running {
	host: HostClient;
	internals: TauriInternals;
	root: HTMLElement;
	app: Record<string, unknown>;
	scheduler: FakeScheduler;
	untrackScroll: () => void;
}

let running: Running | null = null;

/**
 * Boots the real application headlessly: a fresh host process, a seeded
 * repository, the transport seam installed before anything imports it, and the
 * same root `src/main.ts` mounts, started via `startAppServices()`.
 *
 * One host process is one application is one test, so every managed state and
 * the resolved `app_data_dir` isolate without a reset step.
 */
export async function setup(options: SetupOptions = {}): Promise<AppDriver> {
	if (running)
		throw new Error("an application is already running; teardown first");

	const host = await HostClient.spawn({
		otherMachines: options.otherMachines,
		reachedAs: options.reachedAs,
		accounts: options.accounts,
	});
	const internals = new TauriInternals(host);
	const root = document.createElement("div");
	let domInstalled = false;
	let untrackScroll: (() => void) | undefined;

	try {
		await host.invoke("prefs_set", {
			key: "fetch_interval_ms",
			value: options.fetchIntervalMs ?? 0,
		});
		// A wait can distinguish a pending host command from a reply the UI ignored.
		describeTimeout(() => `${host.describeOutstanding()}\n${describeWindow()}`);
		const repoPath = options.repo ? await host.seedRepo(options.repo) : "";
		if (repoPath) await offerInRecents(host, repoPath);

		const fakes = {
			window: new FakeWindow(),
			webview: new FakeWebview(),
			path: new FakePath(host.home),
			menu: new FakeMenu(internals),
			dialog: new FakeDialog(),
			clipboard: new FakeClipboard(),
			opener: new FakeOpener(),
		};
		internals.route([...Object.values(fakes), fakes.menu.resourceHandles]);

		const scheduler = new FakeScheduler();
		driveWaitsWith((elapsedMs) => scheduler.advanceBy(elapsedMs));
		domInstalled = true;
		installDomPolyfills({ viewportHeight: options.viewportHeight });
		internals.install();
		document.body.appendChild(root);

		// The wait for the application to come to rest counts commands and
		// timers, never a module load, so a press that waits on a panel's code
		// would come to rest before it lands.
		await Promise.all(Object.values(repoPanels).map((load) => load()));

		untrackScroll = startAppServices();
		const app = mount(App, {
			target: root,
			context: new Map([[SCHEDULER, scheduler]]),
		});

		running = { host, internals, root, app, scheduler, untrackScroll };
		return new AppDriver(host, internals, fakes, scheduler, repoPath);
	} catch (error) {
		// Setup owns the host and every installed global even before mount succeeds.
		driveWaitsWith(null);
		untrackScroll?.();
		root.remove();
		internals.uninstall();
		if (domInstalled) restoreDomPolyfills();
		describeTimeout(null);
		await host.shutdown();
		throw error;
	}
}

/** Reloads the frontend, keeping the same native process and preference file. */
export async function remount(): Promise<void> {
	if (!running) throw new Error("the application is not running");
	await unmount(running.app);
	setPageFonts({});
	running.app = mount(App, {
		target: running.root,
		context: new Map([[SCHEDULER, running.scheduler]]),
	});
}

/** What `afterEach` hands its hook, as far as teardown reads it. */
interface FinishedTest {
	task: { result?: { state?: string } };
}

/** Unmounts the application, ends the CLI runs still going, reaps the host
 *  process and removes its tempdir `HOME`. A leaked host holds a tempdir open,
 *  which is a defect, not untidiness.
 *
 *  Given the finished test, as `afterEach(teardown)` gives it, a failed test
 *  also prints the application's latest commands and events to stderr, since a
 *  flaky interleaving on CI leaves no other evidence. */
export async function teardown(finished?: FinishedTest): Promise<void> {
	if (!running) return;

	const { host, internals, root, app, untrackScroll } = running;
	running = null;
	const waits = abandonWaits();
	if (finished?.task.result?.state === "fail")
		process.stderr.write(
			`the test was still waiting for: ${waits.join(", ") || "nothing"}\nthe application's latest commands and events, oldest first:\n${internals.describeTrail()}\n`,
		);
	describeTimeout(null);
	driveWaitsWith(null);

	await unmount(app);
	dismissToasts();
	setPageFonts({});
	untrackScroll();
	root.remove();
	internals.uninstall();
	restoreDomPolyfills();
	await host.shutdown();
}

/** Puts the seeded repository where the welcome screen offers it, so the test's
 *  own act is the click rather than the arrangement. */
async function offerInRecents(host: HostClient, path: string): Promise<void> {
	await host.invoke("prefs_set", {
		key: "recent_repos",
		value: [{ name: path.split("/").at(-1), path }],
	});
}
