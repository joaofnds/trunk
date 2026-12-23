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
import type {
	InvokeRecord,
	SentCommand,
	TauriInternals,
} from "../harness/internals.js";
import { driveWaitsWith, waitFor } from "../harness/wait.js";
import { AgentDriver } from "./agent.js";
import { BranchesDriver } from "./branches.js";
import { CommentComposerDriver } from "./comment-composer.js";
import { CommitNotesDriver } from "./commit-notes.js";
import { DiffPaneDriver } from "./diff-pane.js";
import { outsideInert, pressButton } from "./dom.js";
import { EventsDriver } from "./events.js";
import { FileFinderDriver } from "./file-finder.js";
import { FileHistoryDriver } from "./file-history.js";
import { MergeEditorDriver } from "./merge-editor.js";
import { MessageEditorDriver } from "./message-editor.js";
import { RebaseEditorDriver } from "./rebase-editor.js";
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
const NOT_CONNECTED = 'section[aria-label^="Connection to "]';

/** What the band over the shown repository says: its sentence, the lines under
 *  it, and the buttons it offers. */
export interface Band {
	says: string;
	lines: string[];
	offers: string[];
}

/** What the band over the shown repository says of the machine it is on, while
 *  that machine cannot be reached. */
export interface NotConnected {
	says: string;
	/** Why the last try at connecting failed, when one was made. */
	reason: string | null;
	/** What Trunk does next. */
	next: string | null;
	offers: string[];
}

/** The connection band of the repository the window shows. Every tab keeps its
 *  repository mounted, and an inactive tab's is inert. */
function shownBand(): HTMLElement | null {
	return (
		[...document.querySelectorAll<HTMLElement>(NOT_CONNECTED)].find(
			outsideInert,
		) ?? null
	);
}

export interface Fakes {
	window: FakeWindow;
	webview: FakeWebview;
	path: FakePath;
	menu: FakeMenu;
	dialog: FakeDialog;
	clipboard: FakeClipboard;
	opener: FakeOpener;
}

/** A command call the test holds and can wait for. */
export interface AwaitedCall {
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
export class AppDriver {
	/** The tempdir this application's `app_data_dir()` resolves under. */
	readonly home: string;
	readonly repo: RepoDriver;
	readonly branches: BranchesDriver;
	readonly staging: StagingDriver;
	readonly remote: RemoteDriver;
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
		scheduler: FakeScheduler,
		repoPath: string,
	) {
		this.home = host.home;
		this.repo = new RepoDriver(repoPath, fakes.menu);
		this.branches = new BranchesDriver(fakes.menu);
		this.staging = new StagingDriver(fakes.menu);
		this.remote = new RemoteDriver();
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
			host.cliOnOtherMachine(args, repoPath),
		);
		this.contextMenu = fakes.menu;
		this.dialog = fakes.dialog;
		this.clipboard = fakes.clipboard;
		this.opener = fakes.opener;
		this.window = fakes.window;
		this.webview = fakes.webview;
		this.path = fakes.path;
		this.scheduler = scheduler;
	}

	/** Opens the repository `name` names the way the user does, through the
	 *  folder dialog. */
	async openByName(name: string): Promise<void> {
		await this.settled();
		this.dialog.chooses(name);

		await pressButton("Open Repository");
	}

	/** Has the Trunk on the other machines list `paths` as its recent
	 *  repositories. */
	listRecentOnOtherMachines(paths: string[]): void {
		this.host.listRecentOnOtherMachines(paths);
	}

	/** Adds a linked worktree of the seeded repository at `below` the other
	 *  machines' home, where the Trunk there never opened it. */
	addWorktreeOnOtherMachines(below: string): void {
		this.host.addWorktreeOnOtherMachines(this.repo.path, below);
	}

	/** Opens the recent picker the way the user does, with Cmd+R. */
	async openRecentPicker(): Promise<void> {
		await this.settled();
		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);

		await waitFor("the recent picker", () =>
			document.querySelector("dialog[open]"),
		);
	}

	/** What each option the recent picker lists reads, its words joined by
	 *  single spaces. */
	pickerOptions(): string[] {
		return [
			...document.querySelectorAll<HTMLElement>('dialog[open] [role="option"]'),
		].map((option) => option.textContent?.trim().split(/\s+/).join(" ") ?? "");
	}

	/** Chooses the recent picker's option that starts with `words`, once the
	 *  picker lists it. */
	async chooseInPicker(words: string): Promise<void> {
		const option = await this.elapseUntil(
			`the option ${words}`,
			() =>
				[
					...document.querySelectorAll<HTMLElement>(
						'dialog[open] [role="option"]',
					),
				].find((shown) =>
					shown.textContent?.trim().split(/\s+/).join(" ").startsWith(words),
				) ?? null,
		);

		option.click();
	}

	/** Goes into `machine` in the recent picker, once the picker says it
	 *  shares, and returns once the picker lists what is recent there. */
	async enterMachineInPicker(machine: string): Promise<void> {
		await this.chooseInPicker(`${machine} Sharing`);

		await waitFor(`the recent picker in ${machine}`, () =>
			document.querySelector(
				`dialog[open] input[aria-label="Search ${machine}"]`,
			),
		);
	}

	/** Shows the hidden folders on the Mac the recent picker is browsing, with
	 *  Cmd+Shift+. in its field, once the picker browses one. */
	async showHiddenFoldersInPicker(): Promise<void> {
		const field = await waitFor("the recent picker browsing a Mac", () =>
			document.querySelector<HTMLInputElement>(
				'dialog[open] input[aria-label^="Search folders on"]',
			),
		);

		field.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: ".",
				metaKey: true,
				shiftKey: true,
				bubbles: true,
			}),
		);
	}

	/** The name of each tab in the tab bar, in order, as assistive tech reads
	 *  it: a tab on another machine is named for the machine too. */
	tabNames(): string[] {
		return [...document.querySelectorAll<HTMLElement>('[role="tab"]')].map(
			(tab) =>
				tab.getAttribute("aria-label") ??
				tab.textContent?.trim().split(/\s+/).join(" ") ??
				"",
		);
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
	async imageAt(src: string): Promise<{ mime?: string; bytes: number[] }> {
		const served = await this.imageAtRaw(src);
		if (served.status !== 200)
			throw new Error(`no image at ${src}: status ${served.status}`);

		return { mime: served.headers["content-type"], bytes: served.bytes };
	}

	/** Everything the application is telling the user right now, oldest first. */
	toasts(): string[] {
		return [...document.querySelectorAll<HTMLElement>(TOAST)].map(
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

	/** The process of each session a server on another machine began for the
	 *  application, running or ended. */
	serversOnOtherMachines(): number[] {
		return this.host.servers();
	}

	/** Ends every server on another machine from outside the application, the
	 *  way a crash or a dropped link does. */
	endServersOnOtherMachines(): Promise<void> {
		return this.host.endServers();
	}

	/** What the band over the shown repository says, or null while it says
	 *  nothing. */
	band(): Band | null {
		const band = shownBand();
		const says =
			band?.querySelector('[role="status"]')?.textContent?.trim() ?? "";
		if (!band || says === "") return null;

		const lines = [...band.querySelectorAll("p")].map(
			(line) => line.textContent?.trim() ?? "",
		);
		const offers = [...band.querySelectorAll("button")].map(
			(button) => button.textContent?.trim() ?? "",
		);

		return { says, lines, offers };
	}

	/** What the tab says about a machine it is not connected to, or null while
	 *  it says nothing. */
	notConnected(): NotConnected | null {
		const band = this.band();
		if (!band) return null;

		const { says, lines, offers } = band;
		const [reason, next] = lines.length > 1 ? lines : [null, lines[0]];

		return { says, reason: reason ?? null, next: next ?? null, offers };
	}

	/** Takes delta off the network: the link to it dies and it refuses every
	 *  connection until it answers again. */
	deltaStopsAnswering(): Promise<void> {
		return this.host.stopAnswering("delta");
	}

	/** Takes delta off the network and returns once the tab says so. */
	async loseDelta(): Promise<NotConnected> {
		await this.deltaStopsAnswering();

		return this.elapseUntil("what the tab says of delta", () =>
			this.notConnected(),
		);
	}

	/** Takes `machine` off the network the way that says nothing: the link to
	 *  it dies, and every connection to it from then on is taken and never
	 *  answered. */
	goesSilent(machine: string): Promise<void> {
		return this.host.hang(machine);
	}

	deltaGoesSilent(): Promise<void> {
		return this.goesSilent("delta");
	}

	/** Takes delta off the network the way a closed lid does: the link to it
	 *  stays open and carries nothing, and every connection to it from then on
	 *  is taken and never answered. */
	deltaGoesQuiet(): void {
		this.host.quiet("delta");
	}

	/** Has the link to delta carry nothing for as long as a link may, which
	 *  cuts it. The try at connecting again that follows is left to the test. */
	async linkSilenceRunsOut(): Promise<void> {
		const cut = await this.host.linkSilenceRunsOut();
		if (cut === 0)
			throw new Error("the silence of a link passed and no link was made");
	}

	/** Takes delta off the network the way that leaves each try waiting to
	 *  connect: the link to it dies, and no connection to it is made from then
	 *  on, so a try ends only when the application gives it up or quits. */
	deltaNeverConnects(): Promise<void> {
		return this.host.neverConnect("delta");
	}

	/** Has the application quit, and returns once its process has gone. */
	quit(): Promise<void> {
		return this.host.quit();
	}

	/** The sessions on other machines that the application began and that still
	 *  run, and the connections it made that are still open, once each has had
	 *  the time to end. */
	leftRunningOnOtherMachines(): Promise<string[]> {
		return this.host.leftRunning();
	}

	/** Takes delta off the network the way that says nothing, and returns what
	 *  the tab says once the try at connecting again has had its time, which is
	 *  when it says why. */
	async loseDeltaToSilence(): Promise<NotConnected> {
		await this.deltaGoesSilent();
		await this.connectingTakesTooLong();

		return this.saysWhyNotConnected();
	}

	/** What the tab says about a machine it is not connected to, once it says
	 *  why, which is when a try at connecting has failed. */
	saysWhyNotConnected(): Promise<NotConnected> {
		return this.elapseUntil("why the tab says it is not connected", () => {
			const said = this.notConnected();

			return said?.reason ? said : null;
		});
	}

	/** Waits for a try at connecting that no machine answers. */
	async connectionWaits(): Promise<void> {
		await waitFor("a connection that never answers", () =>
			this.connectionsLeftWaiting().length > 0 ? true : null,
		);
	}

	/** Waits for a try at connecting that no machine answers and has it go on
	 *  for longer than goes unsaid, with every other try waiting then. Returns
	 *  once the window is settled. A try the app made by itself when a
	 *  connection ended is told to the window later, so wait for what the tab
	 *  says of it. */
	async connectingOutlastsItsGrace(): Promise<void> {
		await this.connectionWaits();

		const told = await this.host.connectGracePasses();
		if (told === 0)
			throw new Error(
				"the grace of a try at connecting ran out and no try had begun",
			);
		await this.settled();
	}

	/** Waits for a try at connecting that no machine answers and has it run out
	 *  of the time a try may take, with every other try waiting then. Returns
	 *  once the window is settled. It has then heard how a try it asked for
	 *  went. A try the app made by itself when a connection ended is told to the
	 *  window later, so wait for what the tab says of it. */
	async connectingTakesTooLong(): Promise<void> {
		await this.connectionWaits();

		const begun = await this.host.connectDeadlinePasses();
		if (begun === 0)
			throw new Error(
				"the time for a try at connecting ran out and no try had begun",
			);
		await this.settled();
	}

	/** Waits until no connection that never answered is still open. The app
	 *  closes one it gave up on a moment after it says why, since the task that
	 *  holds it ends on its own turn. */
	async connectionsStopWaiting(): Promise<void> {
		await waitFor("the connections that never answered to close", () =>
			this.connectionsLeftWaiting().length > 0 ? null : true,
		);
	}

	/** The connections that never answered and are still waiting. */
	connectionsLeftWaiting(): number[] {
		return this.host.stillWaiting();
	}

	/** Every connection that never answered, waiting or closed. */
	connectionsNeverAnswered(): number[] {
		return this.host.neverAnswered();
	}

	deltaAnswersAgain(): void {
		this.host.answerAgain("delta");
	}

	/** Presses Retry on what the tab says of the machine it is not connected to. */
	retryConnection(): Promise<void> {
		return this.pressInBand("Retry");
	}

	/** Presses the button the band over the shown repository offers as `label`. */
	async pressInBand(label: string): Promise<void> {
		const button = await waitFor(
			`the band's ${label} button`,
			() =>
				[...(shownBand()?.querySelectorAll("button") ?? [])].find(
					(button) => button.textContent?.trim() === label,
				) ?? null,
		);

		button.click();
	}

	/** How many times the window has asked for one more try at a machine it is
	 *  not connected to. */
	triesAtReconnecting(): number {
		return this.invokes().filter(({ cmd }) => cmd === "reconnect_machine")
			.length;
	}

	/** Takes delta off the network the way that delivers late: the link to it
	 *  dies, and what a connection sends it from then on is held until it
	 *  answers again, then delivered. Returns once a try at connecting again is
	 *  held and has gone on for longer than goes unsaid, with the window
	 *  settled. */
	async deltaFallsBehind(): Promise<void> {
		await this.host.holdUntilAnswering("delta");
		await waitFor("a try at connecting to delta held", () =>
			this.host.holding() > 0 ? true : null,
		);

		const told = await this.host.connectGracePasses();
		if (told === 0)
			throw new Error(
				"the grace of a try at connecting ran out and no try had begun",
			);
		await this.settled();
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
