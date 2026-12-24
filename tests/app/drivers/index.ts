import { tick } from "svelte";
import type { UpdateStatus } from "../../../src/lib/command-replies.js";
import type { FakeClipboard } from "../fakes/clipboard.js";
import type { FakeDialog } from "../fakes/dialog.js";
import type { FakeMenu } from "../fakes/menu.js";
import type { FakeOpener } from "../fakes/opener.js";
import type { FakePath } from "../fakes/path.js";
import type { FakeScheduler } from "../fakes/scheduler.js";
import type { FakeWebview } from "../fakes/webview.js";
import type { FakeWindow } from "../fakes/window.js";
import type { HeldCall } from "../harness/held-commands.js";
import type {
	AssetResponse,
	HostClient,
	RepoSpec,
} from "../harness/host-client.js";
import type { TauriInternals } from "../harness/internals.js";
import type { InvokeRecord, SentCommand } from "../harness/sent-command.js";
import { driveWaitsWith, waitFor } from "../harness/wait.js";
import { AgentDriver } from "./agent.js";
import type { AppClock } from "./app-clock.js";
import { BranchesDriver } from "./branches.js";
import { CommentComposerDriver } from "./comment-composer.js";
import { CommitNotesDriver } from "./commit-notes.js";
import { ConnectionBandDriver } from "./connection-band.js";
import { DiffPaneDriver } from "./diff-pane.js";
import { pressButton, textOf } from "./dom.js";
import { EventsDriver } from "./events.js";
import { FileFinderDriver } from "./file-finder.js";
import { FileHistoryDriver } from "./file-history.js";
import { MachinesDriver } from "./machines.js";
import { MergeEditorDriver } from "./merge-editor.js";
import { MessageEditorDriver } from "./message-editor.js";
import { RebaseEditorDriver } from "./rebase-editor.js";
import { RecentPickerDriver } from "./recent-picker.js";
import { RemoteDriver } from "./remote.js";
import { RepoDriver } from "./repo.js";
import { ReviewDriver } from "./review.js";
import { SearchDriver } from "./search.js";
import { StagingDriver } from "./staging.js";
import { ThreadCardsDriver } from "./thread-cards.js";
import { ToolbarDriver } from "./toolbar.js";
import { WayBackDriver } from "./way-back.js";

const TOAST = '.toast-stack [role="status"]';
const FAILED_OPEN = '[role="alert"]';
const OPENING = '[data-testid="welcome-screen"] [role="status"]';

interface Fakes {
	readonly scheduler: FakeScheduler;
	readonly window: FakeWindow;
	readonly webview: FakeWebview;
	readonly path: FakePath;
	readonly menu: FakeMenu;
	readonly dialog: FakeDialog;
	readonly clipboard: FakeClipboard;
	readonly opener: FakeOpener;
}

/** A command call the test holds and can wait for. */
interface AwaitedCall {
	/** Waits until the application has made the call. */
	entered(): Promise<void>;
	release(): void;
}

function awaited(what: string, held: HeldCall): AwaitedCall {
	return {
		entered: async () => {
			await waitFor(`${what} to be held`, () => (held.arrived ? true : null));
		},
		release: () => held.release(),
	};
}

/** The test's view of the running application: per-domain drivers and the Fakes
 *  every surface the harness does not run real is reached through. */
export class AppDriver implements AppClock {
	/** The tempdir this application's `app_data_dir()` resolves under. */
	readonly home: string;
	readonly repo: RepoDriver;
	readonly branches: BranchesDriver;
	readonly staging: StagingDriver;
	readonly remote: RemoteDriver;
	readonly recentPicker = new RecentPickerDriver(this);
	readonly connectionBand = new ConnectionBandDriver(this);
	readonly machines: MachinesDriver;
	readonly review = new ReviewDriver();
	readonly composer = new CommentComposerDriver();
	readonly threads: ThreadCardsDriver;
	readonly commitNotes = new CommitNotesDriver();
	readonly fileFinder = new FileFinderDriver();
	readonly rebaseEditor: RebaseEditorDriver;
	readonly toolbar: ToolbarDriver;
	readonly messageEditor: MessageEditorDriver;
	readonly diffPane: DiffPaneDriver;
	readonly fileHistory: FileHistoryDriver;
	readonly wayBack = new WayBackDriver();
	readonly mergeEditor: MergeEditorDriver;
	readonly search: SearchDriver;
	readonly events: EventsDriver;
	readonly agent: AgentDriver;
	/** An agent on delta, in the seeded repository's directory there. */
	readonly agentOnDelta: AgentDriver;
	readonly contextMenu: FakeMenu;
	readonly dialog: FakeDialog;
	readonly clipboard: FakeClipboard;
	readonly opener: FakeOpener;
	readonly window: FakeWindow;
	readonly webview: FakeWebview;
	readonly path: FakePath;
	/** The application's timers, frozen. A scheduled refresh runs only when a
	 *  test fires them. */
	readonly scheduler: FakeScheduler;

	constructor(
		private readonly host: HostClient,
		private readonly internals: TauriInternals,
		fakes: Fakes,
		repoPath: string,
	) {
		this.home = host.home;
		this.repo = new RepoDriver(repoPath, fakes.menu);
		this.branches = new BranchesDriver(fakes.menu);
		this.staging = new StagingDriver(fakes.menu);
		this.remote = new RemoteDriver();
		this.machines = new MachinesDriver({
			host,
			repoPath,
			band: this.connectionBand,
			clock: this,
		});
		this.threads = new ThreadCardsDriver(() => this.settled());
		this.rebaseEditor = new RebaseEditorDriver(fakes.menu);
		this.toolbar = new ToolbarDriver();
		this.messageEditor = new MessageEditorDriver();
		this.diffPane = new DiffPaneDriver(fakes.menu);
		this.fileHistory = new FileHistoryDriver(fakes.menu);
		this.mergeEditor = new MergeEditorDriver(fakes.menu);
		this.search = new SearchDriver();
		this.events = new EventsDriver(host, internals);
		this.agent = new AgentDriver((args) =>
			host.cli([...args, "--repo", repoPath]),
		);
		this.agentOnDelta = new AgentDriver((args) =>
			host.otherMachines.cli(args, repoPath),
		);
		this.contextMenu = fakes.menu;
		this.dialog = fakes.dialog;
		this.clipboard = fakes.clipboard;
		this.opener = fakes.opener;
		this.window = fakes.window;
		this.webview = fakes.webview;
		this.path = fakes.path;
		this.scheduler = fakes.scheduler;
	}

	/** Opens the repository `name` names the way the user does, through the
	 *  folder dialog. */
	async openByName(name: string): Promise<void> {
		await this.settled();
		this.dialog.chooses(name);

		await pressButton("Open Repository");
	}

	/** The name of each tab in the tab bar, in order, as assistive tech reads
	 *  it: a tab on another machine is named for the machine too. */
	tabNames(): string[] {
		return Array.from(
			document.querySelectorAll<HTMLElement>('[role="tab"]'),
		).map((tab) => tab.getAttribute("aria-label") ?? textOf(tab));
	}

	/** Adds a tab with no repository in it, beside the ones open, and shows it. */
	async newTab(): Promise<void> {
		const add = await waitFor("the New tab button", () =>
			document.querySelector<HTMLButtonElement>('button[aria-label="New tab"]'),
		);

		add.click();
	}

	/**
	 * Opens the seeded repository as the one on delta, by its name there, and
	 * returns once its tab lists the commit `subject`, which the server on delta
	 * has then answered with.
	 */
	async openOnDelta(subject: string): Promise<void> {
		await this.openByName(`tailnet://delta${this.repo.path}`);
		await this.elapseUntil("the commits of the repository on delta", () =>
			this.repo.commitRows().includes(subject) ? true : null,
		);
	}

	/**
	 * Reaches a tracked file no pending change touches the way a reviewer does:
	 * the finder, narrowed to one row, that row opened, and the centre pane left
	 * showing the file's content.
	 */
	async openTrackedFile(query: string): Promise<void> {
		await this.fileFinder.open();
		await this.fileFinder.find(query);
		await waitFor(`the finder narrowed to ${query}`, () =>
			this.fileFinder.rows().length === 1 ? true : null,
		);

		await this.fileFinder.openTopRow();
		await waitFor("the file's content in the pane", () =>
			this.diffPane.contextLines().length > 0 ? true : null,
		);
	}

	/**
	 * What the webview is answered with when an `<img>` names `src`. jsdom loads
	 * no image, so this asks the application for it the way the webview does.
	 */
	imageAtRaw(src: string): Promise<AssetResponse> {
		return this.host.asset(src);
	}

	/**
	 * The image an `<img>` naming `src` shows once it has loaded: its bytes and
	 * the type they are served as. Throws when nothing is served there, which
	 * the webview draws as a broken image.
	 */
	async imageAt(
		src: string,
	): Promise<{ mime?: string; bytes: readonly number[] }> {
		const served = await this.imageAtRaw(src);
		if (served.status !== 200) {
			throw new Error(`no image at ${src}: status ${served.status}`);
		}

		return { mime: served.headers["content-type"], bytes: served.bytes };
	}

	/** Everything the application is telling the user right now, oldest first. */
	toasts(): string[] {
		return Array.from(document.querySelectorAll<HTMLElement>(TOAST)).map(
			(toast) => toast.textContent?.trim() ?? "",
		);
	}

	/** What the welcome screen says about an open that failed, or null when it
	 *  says nothing. */
	failedOpen(): string | null {
		const banner = document.querySelector<HTMLElement>(FAILED_OPEN);

		return banner?.textContent?.trim() ?? null;
	}

	/** What the welcome screen says of an open under way, or null when none is. */
	opening(): string | null {
		const status = document.querySelector<HTMLElement>(OPENING);

		return status?.textContent?.trim() || null;
	}

	/** Cancels the open under way once the welcome screen says `says` of it. */
	async cancelOpen(says: string): Promise<void> {
		await waitFor(`the welcome screen to say ${says}`, () =>
			this.opening() === says ? true : null,
		);

		await pressButton("Cancel");
	}

	/** Every command the harness routed, in the order it saw them. */
	invokes(): readonly InvokeRecord[] {
		return this.internals.invokes;
	}

	/** Has the application quit, and returns once its process has gone. */
	quit(): Promise<void> {
		return this.host.quit();
	}

	/** How many times the window has asked for one more try at a machine it is
	 *  not connected to. */
	triesAtReconnecting(): number {
		return this.invokes().filter(({ cmd }) => cmd === "reconnect_machine")
			.length;
	}

	/** Has Trunk begin preparing for an update, as it does once one has been
	 *  downloaded and the user installs it. */
	async updatePreparationBegins(): Promise<void> {
		await this.host.prepareUpdate();
	}

	/** Asks the repository on delta for a branch named `name` at its head, the
	 *  command the window sends for it, and resolves or rejects as it is
	 *  answered. */
	createBranchOnDelta(name: string): Promise<void> {
		return this.host.invoke("create_branch", {
			path: `tailnet://delta${this.repo.path}`,
			name,
			fromOid: null,
		});
	}

	updateStatus(): Promise<UpdateStatus> {
		return this.host.invoke("updates_status");
	}

	/** Seeds one more repository on the host and returns its path, for a test
	 *  that needs several real repositories open at once. */
	seedRepo(spec: RepoSpec): Promise<string> {
		return this.host.seedRepo(spec);
	}

	/** Writes a pref directly to the host, the way the application's own
	 *  `prefs_set` would, so a test can arrange stored state (e.g. a persisted
	 *  hidden-ref set) before the gesture that reads it back. */
	async seedPref(key: string, value: unknown): Promise<void> {
		await this.host.invoke("prefs_set", { key, value });
	}

	readPref<T>(key: string): Promise<T | null> {
		return this.host.invoke("prefs_get", { key });
	}

	/** Freezes every read of the named pref before it reaches the host, so a test
	 *  can inspect a render from between two mount effects that race to resolve.
	 *  Returns the release. */
	holdPrefsGet(key: string): () => void {
		return this.internals.held.every("prefs_get", { key });
	}

	/** Freezes a frontend command before it reaches the application host. */
	holdCommand(command: SentCommand): () => void {
		return this.internals.held.every(command);
	}

	/** Freezes the next call of a frontend command that carries `args` before it
	 *  reaches the application host. */
	holdNextCommand(
		command: SentCommand,
		args: Readonly<Record<string, unknown>> = {},
	): AwaitedCall {
		return awaited(command, this.internals.held.next(command, args));
	}

	/** Pauses delivery of the next successful reply after the real host returns. */
	holdNextCommandReply(command: SentCommand): AwaitedCall {
		return awaited(
			`the answer to ${command}`,
			this.internals.held.nextReply(command),
		);
	}

	/** How many times the application has refetched the commit graph. What a
	 *  scheduled refresh is observable as when the graph it produces is
	 *  unchanged. */
	refreshes(): number {
		return this.count("refresh_commit_graph");
	}

	/** How many times the application has sent `command`. */
	count(command: SentCommand): number {
		return this.internals.invokes.filter(({ cmd }) => cmd === command).length;
	}

	/** Waits until the application has sent `command` `times` times. */
	async untilSent(command: SentCommand, times: number): Promise<void> {
		await waitFor(`${command} to be sent ${times} times`, () =>
			this.count(command) === times ? true : null,
		);
	}

	/** Has waits leave the application's clock where the test puts it. */
	stopClock(): void {
		driveWaitsWith(null);
	}

	/** Notes a step of the test and the state of the clock among the commands and
	 *  events a failed test prints. */
	mark(step: string): void {
		this.internals.mark(`${step}, ${this.scheduler.describe()}`);
	}

	/**
	 * Runs the application's scheduled work: fires every foreground timer armed
	 * so far. A `repo-changed` emit arms one only for a reader that finished less
	 * than `REPO_CHANGE_DELAY_MS` of virtual time ago, and starts every other
	 * reader at once, so there can be nothing to fire. What the work goes on to
	 * do is still asynchronous, so the assertion after this waits on the state
	 * it expects.
	 */
	elapse(): void {
		this.scheduler.flushForeground();
	}

	/** Advances only timers whose virtual deadline falls in this interval. */
	advanceBy(elapsedMs: number): void {
		this.scheduler.advanceBy(elapsedMs);
	}

	/**
	 * Waits for `condition`, firing the application's timers as they arm. One
	 * user action can produce several `repo-changed` emits and catch-up timers;
	 * the test asserts on the state it wants rather than
	 * counting emits it does not control.
	 */
	async elapseUntil<T>(description: string, condition: () => T | null) {
		return waitFor(description, () => {
			const value = condition();
			if (value !== null) return value;
			this.scheduler.flushForeground();

			return null;
		});
	}

	/**
	 * Runs every scheduled refresh to completion, so the next gesture acts on a
	 * view that will not re-render under it. A refresh that lands mid-gesture
	 * discards a selection the test had just made.
	 *
	 * Quiet has to hold twice, either side of a Svelte flush. The scheduled
	 * callback only bumps a signal; the invoke it leads to is issued from an
	 * effect a microtask later, so a single sample can see no timer and no
	 * invoke while a refresh is already on its way.
	 */
	async settled(): Promise<void> {
		for (;;) {
			await this.elapseUntil("the application's timers to run out", () =>
				this.quiet() ? true : null,
			);
			await tick();
			if (this.quiet()) break;
		}
		this.internals.mark("settled");
	}

	/**
	 * Waits until the application has put `count` questions to the user, then
	 * settles what the answers started. The dialog plugin loads on the first
	 * question, and no command the harness counts covers that load, so
	 * `settled()` alone can return before the question is asked.
	 */
	async settledAfterQuestions(count: number): Promise<void> {
		await this.elapseUntil(`question ${count} to be asked`, () =>
			this.dialog.questions.length >= count ? true : null,
		);
		await this.settled();
	}

	/**
	 * Scrolls the commit graph to the end of history, the way a user does: to the
	 * bottom, let what that asks for arrive, and again, until a scroll to the
	 * bottom brings back nothing new.
	 *
	 * The graph pages as the viewport reaches the end of the rows it holds, so
	 * reaching the oldest commit takes as many gestures as the history has pages,
	 * and a test cannot know that number. Letting each page arrive is what
	 * `settled()` does, and skipping it reads the depth from before the request:
	 * a working pager then looks stalled.
	 */
	async scrollToOldest(): Promise<void> {
		let previous = -1;

		while (this.repo.loadedDepth() > previous) {
			previous = this.repo.loadedDepth();
			await this.repo.scrollToTail();
			await this.settled();
		}
	}

	/** Whether the application has acted on the answer to every command it
	 *  sent, one the test still holds back included. */
	get answeredEverything(): boolean {
		return this.internals.pendingInvokes === 0;
	}

	/** Nothing armed and nothing that can still move, as of this instant. */
	private quiet(): boolean {
		return (
			this.scheduler.pendingForeground === 0 &&
			this.internals.runningInvokes === 0
		);
	}
}
