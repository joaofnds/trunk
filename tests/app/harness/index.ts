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
import {
	abandonWaits,
	describeTimeout,
	driveWaitsWith,
	waitFor,
} from "./wait.js";
import { describeWindow } from "./window-text.js";

export type { RepoSpec, SpecStep } from "./host-client.js";

interface SetupOptions {
	readonly repo?: RepoSpec;
	/** Routine workflows disable automatic checks; scheduling scenarios opt in. */
	readonly fetchIntervalMs?: number;
	/** The scroll viewport's height, for a test that needs a list shorter than
	 *  its own content so it scrolls and culls. Defaults to a viewport tall
	 *  enough that nothing does. */
	readonly viewportHeight?: number;
	/** Whether the application reaches other machines, as `HostOptions` says. */
	readonly otherMachines?: boolean;
	/** Who the other machines say a connection comes from, as `HostOptions`
	 *  says. */
	readonly reachedAs?: ReachedAs;
	/** The accounts a person signs in to on this machine, as `HostOptions`
	 *  says. */
	readonly accounts?: readonly string[];
}

interface Running {
	readonly host: HostClient;
	readonly internals: TauriInternals;
	readonly root: HTMLElement;
	readonly app: Readonly<Record<string, unknown>>;
	readonly scheduler: FakeScheduler;
	/** Undoes, newest first, everything setup did. */
	readonly undo: AsyncDisposableStack;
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
	if (running) {
		throw new Error("an application is already running; teardown first");
	}

	await using undo = new AsyncDisposableStack();
	const host = await HostClient.spawn({
		otherMachines: options.otherMachines,
		reachedAs: options.reachedAs,
		accounts: options.accounts,
	});
	undo.defer(() => host.shutdown());
	const scheduler = new FakeScheduler();
	// A wait can distinguish a pending host command from a reply the UI ignored.
	describeTimeout(() =>
		[host.describeOutstanding(), scheduler.describe(), describeWindow()].join(
			"\n",
		),
	);
	undo.defer(() => describeTimeout(null));

	const repoPath = await arrange(host, options);
	const internals = new TauriInternals(host);
	const fakes = fakesOf(host, internals);
	driveWaitsWith((elapsedMs) => scheduler.advanceBy(elapsedMs));
	undo.defer(() => driveWaitsWith(null));

	installDomPolyfills({ viewportHeight: options.viewportHeight });
	undo.defer(restoreDomPolyfills);
	internals.install();
	undo.defer(() => internals.uninstall());
	const root = document.body.appendChild(document.createElement("div"));
	undo.defer(() => root.remove());

	// The wait for the application to come to rest counts commands and
	// timers, never a module load, so a press that waits on a panel's code
	// would come to rest before it lands.
	await Promise.all(Object.values(repoPanels).map((load) => load()));

	undo.defer(startAppServices());
	const app = mountApp(root, scheduler);
	running = { host, internals, root, app, scheduler, undo: undo.move() };
	return new AppDriver(host, internals, { ...fakes, scheduler }, repoPath);
}

function mountApp(
	target: HTMLElement,
	scheduler: FakeScheduler,
): Record<string, unknown> {
	return mount(App, {
		target,
		context: new Map([[SCHEDULER, scheduler]]),
	});
}

/** Stores the preferences the test starts from and makes its repository, whose
 *  path it returns, or an empty one for a test without a repository. */
async function arrange(
	host: HostClient,
	options: SetupOptions,
): Promise<string> {
	await host.invoke("prefs_set", {
		key: "fetch_interval_ms",
		value: options.fetchIntervalMs ?? 0,
	});
	if (!options.repo) return "";

	const repoPath = await host.seedRepo(options.repo);
	await offerInRecents(host, repoPath);
	return repoPath;
}

/** The fakes for what the operating system answers, taking the calls
 *  `internals` is given for them. */
function fakesOf(host: HostClient, internals: TauriInternals) {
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

	return fakes;
}

/** Reloads the frontend, keeping the same native process and preference file. */
export async function remount(): Promise<void> {
	if (!running) throw new Error("the application is not running");

	await unmount(running.app);
	setPageFonts({});
	running = { ...running, app: mountApp(running.root, running.scheduler) };
}

/** What `afterEach` hands its hook, as far as teardown reads it. */
interface FinishedTest {
	readonly task: { readonly result?: { readonly state?: string } };
}

/** Unmounts the application, ends the CLI runs still going, reaps the host
 *  process and removes its tempdir `HOME`. A leaked host holds a tempdir open,
 *  which is a defect, not untidiness, so an application that fails to unmount
 *  has its host ended all the same.
 *
 *  Given the finished test, as `afterEach(teardown)` gives it, a failed test
 *  also prints the application's latest commands and events to stderr, since a
 *  flaky interleaving on CI leaves no other evidence. */
export async function teardown(finished?: FinishedTest): Promise<void> {
	if (!running) return;

	const { host, internals, app } = running;
	await using _undo = running.undo;
	running = null;
	const waits = abandonWaits();
	if (finished?.task.result?.state === "fail") {
		process.stderr.write(
			`the test was still waiting for: ${waits.join(", ") || "nothing"}\nthe application's latest commands and events, oldest first:\n${internals.describeTrail()}\n`,
		);
	}

	await unmount(app);
	// The application queues its saves in module state, which the next test in
	// the file shares, so a save left unanswered here would hold back its saves.
	internals.held.releaseAll();
	await waitFor("the closed window's last commands to be answered", () =>
		internals.pendingInvokes === 0 || host.ended ? true : null,
	);
	dismissToasts();
	setPageFonts({});
}

/** Puts the seeded repository where the welcome screen offers it, so the test's
 *  own act is the click rather than the arrangement. */
async function offerInRecents(host: HostClient, path: string): Promise<void> {
	await host.invoke("prefs_set", {
		key: "recent_repos",
		value: [{ name: path.split("/").at(-1), path }],
	});
}
