// The app loads these two when a dialog or a menu first opens. Loading them here
// leaves the replies as all a test waits for.
import "@tauri-apps/api/menu";
import "@tauri-apps/plugin-dialog";
import { fireEvent } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import { FakeClipboard } from "../../../tests/app/fakes/clipboard.js";
import { FakeDialog } from "../../../tests/app/fakes/dialog.js";
import { FakeMenu } from "../../../tests/app/fakes/menu.js";
import { FakeOpener } from "../../../tests/app/fakes/opener.js";
import { FakePath } from "../../../tests/app/fakes/path.js";
import { FakeWebview } from "../../../tests/app/fakes/webview.js";
import { FakeWindow } from "../../../tests/app/fakes/window.js";
import type { EventHandler } from "../../../tests/app/harness/host-client.js";
import {
	type HostChannel,
	TauriInternals,
} from "../../../tests/app/harness/internals.js";
import type {
	Replies,
	SentArguments,
	SentCommand,
} from "../../../tests/app/harness/sent-command.js";
import type { DiffStat, GraphResponse } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import type { RepoChanged } from "../../lib/repo-change-subscription.js";
import { creditsReply } from "./credits-reply.js";
import { EMPTY_REPOSITORY } from "./empty-repository.js";
import { type HeldReply, type Matches, NextReplies } from "./next-replies.js";
import { PreferenceFile } from "./preference-file.js";
import { repliesShown } from "./replies-shown.js";
import { SeededGraph } from "./seeded-graph.js";

type Answer<Command extends SentCommand> = (
	args: SentArguments[Command],
) => Replies[Command] | Promise<Replies[Command]>;

export class RepositoryReadHost implements HostChannel {
	readonly preferences = new PreferenceFile();
	readonly requests: Array<{
		cmd: SentCommand;
		args: Record<string, unknown>;
	}> = [];
	private readonly answerers = new Map<
		SentCommand,
		(args: Record<string, unknown>) => unknown
	>();
	private readonly nextReplies = new NextReplies();
	private readonly unanswered = new Set<SentCommand>();
	private readonly eventHandlers: EventHandler[] = [];
	private readonly registrations = new Map<string, number[]>();
	private nextListener = 1;
	private readonly transport = new TauriInternals(this);
	readonly contextMenu = new FakeMenu(this.transport);
	readonly dialog = new FakeDialog();
	readonly clipboard = new FakeClipboard();
	readonly opener = new FakeOpener();
	readonly webview = new FakeWebview();

	/** A host that answers every command the window sends until the test ends. */
	static untilTestEnds(): RepositoryReadHost {
		const host = new RepositoryReadHost();
		host.install();
		onTestFinished(() => host.dispose());

		return host;
	}

	install(): void {
		this.transport.route([
			new FakeWindow(),
			this.webview,
			new FakePath("/test"),
			this.contextMenu,
			this.contextMenu.resourceHandles,
			this.dialog,
			this.clipboard,
			this.opener,
		]);
		this.transport.install();
	}

	/** Fails the test that sent a command this host has no answer for, since the
	 *  application may have caught the refusal. */
	dispose(): void {
		this.transport.uninstall();
		this.nextReplies.abandon();
		const unanswered = Array.from(this.unanswered);
		this.unanswered.clear();
		if (unanswered.length > 0) {
			throw new Error(`No answer is seeded for ${unanswered.join(", ")}`);
		}
	}

	reset(): void {
		this.preferences.clear();
		this.answerers.clear();
		this.nextReplies.clear();
		this.registrations.clear();
		this.requests.length = 0;
		this.dialog.reset();
		this.clipboard.reset();
		this.opener.reset();
		this.webview.reset();
	}

	holdCommand(command: SentCommand): () => void {
		return this.transport.held.every(command);
	}

	/** Has the graph read `response` a page at a time, and the stats of its
	 *  commits with it. */
	seedGraph(
		response: GraphResponse,
		stats: Readonly<Record<string, DiffStat>> = {},
	): void {
		const graph = new SeededGraph(response);

		this.answers("get_commit_graph", (args) => graph.page(args));
		this.answers("refresh_commit_graph", (args) => graph.refreshed(args));
		this.answers("get_commit_stats", (args) => graph.statsPage(stats, args));
	}

	seedResponse<Command extends SentCommand>(
		command: Command,
		response: Replies[Command],
	): void {
		this.answers(command, () => response);
	}

	/** Has each command succeed with nothing to say. */
	accepts(...commands: readonly SentCommand[]): void {
		for (const command of commands) this.answerers.set(command, () => null);
	}

	/** Every call of `command` from now on fails with `error`. */
	refuses(command: SentCommand, error: TrunkError): void {
		this.answerers.set(command, () => {
			throw error;
		});
	}

	/** Only the next call of `command` that `matches` fails with `error`. */
	refusesNext<Command extends SentCommand>(
		command: Command,
		error: TrunkError,
		matches: Matches<Command> = () => true,
	): void {
		this.nextReplies.refuse(command, error, matches);
	}

	/** Works out the answer to each call of `command` from now on. */
	answers<Command extends SentCommand>(
		command: Command,
		answer: Answer<Command>,
	): void {
		this.answerers.set(command, (args) =>
			answer(args as SentArguments[Command]),
		);
	}

	/** Every command sent, oldest first. */
	get commands(): readonly SentCommand[] {
		return this.requests.map(({ cmd }) => cmd);
	}

	/** The events the window sent, oldest first. */
	get emitted(): readonly string[] {
		return this.sent("plugin:event|emit").map(({ event }) => String(event));
	}

	/** What each call of `command` carried, oldest first. */
	sent<Command extends SentCommand>(
		command: Command,
	): readonly SentArguments[Command][] {
		return this.requests
			.filter(({ cmd }) => cmd === command)
			.map(({ args }) => args as SentArguments[Command]);
	}

	/** Leaves the next call of `command` running until the test settles it. */
	holdNextReply<Command extends SentCommand>(
		command: Command,
		matches: Matches<Command> = () => true,
	): HeldReply<Command> {
		return this.nextReplies.hold(command, matches);
	}

	/** Right-clicks `element`. */
	async openMenuOn(element: Element): Promise<void> {
		await fireEvent.contextMenu(element);
		await repliesShown();
	}

	/** Picks `label` in the menu on screen. */
	async choose(label: string): Promise<void> {
		this.contextMenu.choose(label);
		await repliesShown();
	}

	async chooseOn(element: Element, label: string): Promise<void> {
		await this.openMenuOn(element);
		await this.choose(label);
	}

	async emitRepoChanged(payload: RepoChanged): Promise<void> {
		await this.emit("repo-changed", payload);
	}

	async emit(event: string, payload: unknown): Promise<void> {
		await this.transport.registrationsSettled();
		for (const handler of this.eventHandlers) handler(event, payload);
	}

	count(command: SentCommand): number {
		return this.requests.filter(({ cmd }) => cmd === command).length;
	}

	listenerIds(event: string): readonly number[] {
		return this.registrations.get(event) ?? [];
	}

	onEvent(handler: EventHandler): void {
		this.eventHandlers.push(handler);
	}

	async invoke<T>(
		cmd: SentCommand,
		args: unknown = {},
		onReply?: (value: T) => void,
	): Promise<T> {
		const input = args as Record<string, unknown>;
		this.requests.push({ cmd, args: input });
		const answered = await this.answer(cmd, input);
		// Tauri sends an answer of nothing as null.
		const answer = answered ?? null;
		onReply?.(answer as T);

		return answer as T;
	}

	private async answer(
		cmd: SentCommand,
		args: Record<string, unknown>,
	): Promise<unknown> {
		const next = this.nextReplies.take(cmd, args);
		if (next) return next;

		const answerer = this.answerers.get(cmd);
		if (answerer) return answerer(args);

		if (Object.hasOwn(EMPTY_REPOSITORY, cmd)) {
			return EMPTY_REPOSITORY[cmd as keyof typeof EMPTY_REPOSITORY];
		}

		return this.machineAnswer(cmd, args);
	}

	/** What the window hears of its own events, its preferences and the paths and
	 *  lines it names, over whatever the repository holds. */
	private async machineAnswer(
		cmd: SentCommand,
		args: Record<string, unknown>,
	): Promise<unknown> {
		switch (cmd) {
			case "plugin:event|listen":
				return this.register(String(args.event));
			case "plugin:event|unlisten":
				return null;
			case "plugin:event|emit":
				await this.emit(String(args.event), args.payload);
				return null;
			case "get_file_label_style":
				return this.preferences.get("file_label_style") ?? "filename-first";
			case "prefs_get":
				return this.preferences.get(String(args.key)) ?? null;
			case "prefs_set":
				this.preferences.set(String(args.key), args.value);
				return null;
			case "prefs_open_tabs":
				return this.preferences.tabSession;
			case "prefs_set_tabs":
				this.preferences.saveTabs(args as SentArguments["prefs_set_tabs"]);
				return null;
			case "canonical_repo_path":
				return args.path;
			case "line_credits":
				return creditsReply(args as SentArguments["line_credits"], null);
			default:
				return this.refuseUnanswered(cmd);
		}
	}

	private register(event: string): number {
		const id = this.nextListener++;
		this.registrations.set(event, [...this.listenerIds(event), id]);

		return id;
	}

	private refuseUnanswered(cmd: SentCommand): never {
		this.unanswered.add(cmd);

		throw {
			code: "unknown_error",
			message: `No answer is seeded for ${cmd}`,
		} satisfies TrunkError;
	}
}
