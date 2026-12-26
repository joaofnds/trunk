import { tick } from "svelte";
import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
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
import { CommitDetailDriver } from "./commit-detail.js";
import { CommitNotesDriver } from "./commit-notes.js";
import { ConnectionBandDriver } from "./connection-band.js";
import { DiffPaneDriver } from "./diff-pane.js";
import { pressButton } from "./dom.js";
import { EventsDriver } from "./events.js";
import { FileFinderDriver } from "./file-finder.js";
import { FileHistoryDriver } from "./file-history.js";
import { MachinesDriver } from "./machines.js";
import { MergeEditorDriver } from "./merge-editor.js";
import { MessageEditorDriver } from "./message-editor.js";
import { RebaseEditorDriver } from "./rebase-editor.js";
import { RecentPickerDriver } from "./recent-picker.js";
import { RefPillsDriver } from "./ref-pills.js";
import { RemoteDriver } from "./remote.js";
import { RepoDriver } from "./repo.js";
import { ReviewDriver } from "./review.js";
import { SearchDriver } from "./search.js";
import { StagingDriver } from "./staging.js";
import { ThreadCardsDriver } from "./thread-cards.js";
import { ToolbarDriver } from "./toolbar.js";
import { WayBackDriver } from "./way-back.js";

const TOAST = '[role="log"][aria-label="Notifications"] > *';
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

interface AwaitedCall {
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

export class AppDriver implements AppClock {
	readonly home: string;
	readonly repo: RepoDriver;
	readonly refPills: RefPillsDriver;
	readonly commitDetail: CommitDetailDriver;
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
	readonly agentOnDelta: AgentDriver;
	readonly contextMenu: FakeMenu;
	readonly dialog: FakeDialog;
	readonly clipboard: FakeClipboard;
	readonly opener: FakeOpener;
	readonly window: FakeWindow;
	readonly webview: FakeWebview;
	readonly path: FakePath;
	readonly scheduler: FakeScheduler;

	constructor(
		private readonly host: HostClient,
		private readonly internals: TauriInternals,
		fakes: Fakes,
		repoPath: string,
	) {
		this.home = host.home;
		this.repo = new RepoDriver(repoPath, fakes.menu);
		this.refPills = new RefPillsDriver(fakes.menu);
		this.commitDetail = new CommitDetailDriver(fakes.menu);
		this.branches = new BranchesDriver(fakes.menu);
		this.staging = new StagingDriver(fakes.menu);
		this.remote = new RemoteDriver(fakes.menu);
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

	async openByName(name: string): Promise<void> {
		await this.settled();
		this.dialog.chooses(name);

		await pressButton("Open Repository");
	}

	tabNames(): string[] {
		return Array.from(
			document.querySelectorAll<HTMLElement>('[role="tab"]'),
		).map((tab) => tab.getAttribute("aria-label") ?? textOf(tab));
	}

	async newTab(): Promise<void> {
		const add = await waitFor("the New tab button", () =>
			document.querySelector<HTMLButtonElement>('button[aria-label="New tab"]'),
		);

		add.click();
	}

	async openOnDelta(subject: string): Promise<void> {
		await this.openByName(`tailnet://delta${this.repo.path}`);
		await this.elapseUntil("the commits of the repository on delta", () =>
			this.repo.commitRows().includes(subject) ? true : null,
		);
	}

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

	imageAtRaw(src: string): Promise<AssetResponse> {
		return this.host.asset(src);
	}

	async imageAt(
		src: string,
	): Promise<{ mime?: string; bytes: readonly number[] }> {
		const served = await this.imageAtRaw(src);
		if (served.status !== 200) {
			throw new Error(`no image at ${src}: status ${served.status}`);
		}

		return { mime: served.headers["content-type"], bytes: served.bytes };
	}

	toasts(): string[] {
		return Array.from(document.querySelectorAll<HTMLElement>(TOAST)).map(
			(toast) => toast.textContent?.trim() ?? "",
		);
	}

	failedOpen(): string | null {
		const banner = document.querySelector<HTMLElement>(FAILED_OPEN);

		return banner?.textContent?.trim() ?? null;
	}

	opening(): string | null {
		const status = document.querySelector<HTMLElement>(OPENING);

		return status?.textContent?.trim() || null;
	}

	async cancelOpen(says: string): Promise<void> {
		await waitFor(`the welcome screen to say ${says}`, () =>
			this.opening() === says ? true : null,
		);

		await pressButton("Cancel");
	}

	invokes(): readonly InvokeRecord[] {
		return this.internals.invokes;
	}

	quit(): Promise<void> {
		return this.host.quit();
	}

	triesAtReconnecting(): number {
		return this.invokes().filter(({ cmd }) => cmd === "reconnect_machine")
			.length;
	}

	async updatePreparationBegins(): Promise<void> {
		await this.host.prepareUpdate();
	}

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

	seedRepo(spec: RepoSpec): Promise<string> {
		return this.host.seedRepo(spec);
	}

	async seedPref(key: string, value: unknown): Promise<void> {
		await this.host.invoke("prefs_set", { key, value });
	}

	readPref<T>(key: string): Promise<T | null> {
		return this.host.invoke("prefs_get", { key });
	}

	holdPrefsGet(key: string): () => void {
		return this.internals.held.every("prefs_get", { key });
	}

	holdCommand(command: SentCommand): () => void {
		return this.internals.held.every(command);
	}

	holdNextCommand(
		command: SentCommand,
		args: Readonly<Record<string, unknown>> = {},
	): AwaitedCall {
		return awaited(command, this.internals.held.next(command, args));
	}

	holdNextCommandReply(command: SentCommand): AwaitedCall {
		return awaited(
			`the answer to ${command}`,
			this.internals.held.nextReply(command),
		);
	}

	refreshes(): number {
		return this.count("refresh_commit_graph");
	}

	count(command: SentCommand): number {
		return this.internals.invokes.filter(({ cmd }) => cmd === command).length;
	}

	async untilSent(command: SentCommand, times: number): Promise<void> {
		await waitFor(`${command} to be sent ${times} times`, () =>
			this.count(command) === times ? true : null,
		);
	}

	stopClock(): void {
		driveWaitsWith(null);
	}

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

	async scrollToOldest(): Promise<void> {
		let previous = -1;

		while (this.repo.loadedDepth() > previous) {
			previous = this.repo.loadedDepth();
			await this.repo.scrollToTail();
			await this.settled();
		}
	}

	get answeredEverything(): boolean {
		return this.internals.pendingInvokes === 0;
	}

	private quiet(): boolean {
		return (
			this.scheduler.pendingForeground === 0 &&
			this.internals.runningInvokes === 0
		);
	}
}
