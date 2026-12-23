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
	type SentCommand,
	TauriInternals,
} from "../../../tests/app/harness/internals.js";
import type {
	GraphResponse,
	Macs,
	PushTarget,
	SharingState,
} from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import type { RepoChanged } from "../../lib/repo-change-subscription.js";
import { creditsReply } from "./credits-reply.js";
import { NO_UPDATES } from "./no-updates.js";
import { repliesShown } from "./replies-shown.js";

const GRAPH_PAGE = 200;

const SHARING_OFF: SharingState = {
	kind: "off",
	reasons: [],
	mapping: null,
	squatter: null,
	stopped: null,
	canTurnOn: true,
	canTurnOff: false,
	machine: null,
	cutAfterSeconds: 60,
};

type Answer = (args: Record<string, unknown>) => unknown;

export interface HeldReply {
	entered: Promise<Record<string, unknown>>;
	release(value: unknown): void;
	reject(error: TrunkError | string): void;
}

interface ReplyBarrier {
	matches(args: Record<string, unknown>): boolean;
	wait(args: Record<string, unknown>): Promise<unknown>;
}

export class RepositoryReadHost implements HostChannel {
	readonly preferences = new Map<string, unknown>();
	readonly requests: Array<{
		cmd: SentCommand;
		args: Record<string, unknown>;
	}> = [];
	private readonly responses = new Map<SentCommand, unknown>();
	private readonly answerers = new Map<SentCommand, Answer>();
	private readonly unanswered = new Set<SentCommand>();
	private graph: GraphResponse | undefined;
	private readonly barriers = new Map<SentCommand, ReplyBarrier[]>();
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
		const unanswered = [...this.unanswered];
		this.unanswered.clear();
		if (unanswered.length > 0)
			throw new Error(`No answer is seeded for ${unanswered.join(", ")}`);
	}

	reset(): void {
		this.preferences.clear();
		this.responses.clear();
		this.answerers.clear();
		this.graph = undefined;
		this.barriers.clear();
		this.registrations.clear();
		this.requests.length = 0;
		this.dialog.reset();
		this.clipboard.reset();
		this.opener.reset();
		this.webview.reset();
	}

	holdCommand(command: SentCommand): () => void {
		return this.transport.holdCommand(command);
	}

	seedGraph(response: GraphResponse): void {
		this.graph = response;
	}

	seedResponse(command: SentCommand, response: unknown): void {
		this.answerers.delete(command);
		this.responses.set(command, response);
	}

	/** Has each command succeed with nothing to say. */
	accepts(...commands: SentCommand[]): void {
		for (const command of commands) this.seedResponse(command, null);
	}

	/** Every call of `command` from now on fails with `error`. */
	refuses(command: SentCommand, error: TrunkError): void {
		this.answers(command, () => {
			throw error;
		});
	}

	/** Only the next call of `command` fails with `error`. */
	refusesNext(command: SentCommand, error: TrunkError): void {
		const queued = this.barriers.get(command) ?? [];
		queued.push({ matches: () => true, wait: () => Promise.reject(error) });
		this.barriers.set(command, queued);
	}

	/** Works out the answer to each call of `command` from now on. */
	answers(command: SentCommand, answer: Answer): void {
		this.answerers.set(command, answer);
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
	sent(command: SentCommand): readonly Record<string, unknown>[] {
		return this.requests
			.filter(({ cmd }) => cmd === command)
			.map(({ args }) => args);
	}

	/** Leaves the next call of `command` running until the test settles it. */
	holdNextReply(
		command: SentCommand,
		matches: ReplyBarrier["matches"] = () => true,
	): HeldReply {
		let entered!: (args: Record<string, unknown>) => void;
		let release!: (value: unknown) => void;
		let reject!: HeldReply["reject"];
		const observed = new Promise<Record<string, unknown>>((resolve) => {
			entered = resolve;
		});
		const answer = new Promise<unknown>((resolve, fail) => {
			release = resolve;
			reject = fail;
		});
		const queued = this.barriers.get(command) ?? [];
		queued.push({
			matches,
			wait: (args) => {
				entered(args);
				return answer;
			},
		});
		this.barriers.set(command, queued);

		return {
			entered: observed,
			release,
			reject,
		};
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
		const answer = await this.answer(cmd, input);
		if (cmd === "plugin:event|listen" && typeof answer === "number") {
			const event = String(input.event);
			const ids = this.registrations.get(event) ?? [];
			ids.push(answer);
			this.registrations.set(event, ids);
		}
		onReply?.(answer as T);

		return answer as T;
	}

	private async answer(
		cmd: SentCommand,
		args: Record<string, unknown>,
	): Promise<unknown> {
		const queued = this.barriers.get(cmd);
		if (queued) {
			const index = queued.findIndex((barrier) => barrier.matches(args));
			if (index !== -1) {
				const [barrier] = queued.splice(index, 1);
				return barrier.wait(args);
			}
		}
		const answerer = this.answerers.get(cmd);
		if (answerer) return answerer(args);

		if (
			(cmd === "get_commit_graph" || cmd === "refresh_commit_graph") &&
			this.graph &&
			!this.responses.has(cmd)
		) {
			const { loaded, revision, shownRevision, through } = args;
			if (shownRevision === this.graph.revision) return null;
			if (typeof revision === "number" && revision !== this.graph.revision) {
				throw {
					code: "graph_changed",
					message: "The graph revision changed",
				} satisfies TrunkError;
			}

			let offset = Number(args.offset ?? 0);
			let count = GRAPH_PAGE;
			if (typeof loaded === "number") {
				offset = 0;
				count = Math.max(loaded, GRAPH_PAGE);
			} else if (typeof through === "string") {
				const row = this.graph.commits.findIndex(({ oid }) => oid === through);
				if (row < 0) return null;

				count = Math.max(GRAPH_PAGE, row + GRAPH_PAGE - offset);
			}
			return {
				...this.graph,
				commits: this.graph.commits.slice(offset, offset + count),
			};
		}
		if (cmd === "get_commit_stats" && this.graph && this.responses.has(cmd)) {
			const stats = this.responses.get(cmd) as Record<string, unknown>;
			const offset = Number(args.offset ?? 0);
			const count = Math.min(200, Number(args.count ?? 200));
			return Object.fromEntries(
				this.graph.commits
					.slice(offset, offset + count)
					.filter(({ oid }) => oid in stats)
					.map(({ oid }) => [oid, stats[oid]]),
			);
		}
		if (this.responses.has(cmd)) return this.responses.get(cmd);

		switch (cmd) {
			case "plugin:event|listen":
				return this.nextListener++;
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
				return {
					writer: 1,
					tabs: this.preferences.get("open_tabs") ?? null,
					tabGroups: this.preferences.get("tab_groups") ?? null,
					activeTabId: this.preferences.get("active_tab_id") ?? null,
				};
			case "prefs_set_tabs":
				this.preferences.set("open_tabs", args.tabs);
				this.preferences.set("tab_groups", args.tabGroups);
				this.preferences.set("active_tab_id", args.activeTabId);
				return null;
			case "canonical_repo_path":
				return args.path;
			case "open_repo":
			case "close_repo":
			case "set_traffic_light_zoom":
			case "updates_drained":
			case "updates_resume":
			case "get_user_name":
			case "head_oid":
			case "highlight_merge_output":
				return null;
			case "check_undo_available":
				return false;
			case "get_push_target":
				return { remote: null, branch: null } satisfies PushTarget;
			case "sharing_state":
				return SHARING_OFF;
			case "list_macs":
				return { kind: "no_tailscale" } satisfies Macs;
			case "updates_status":
			case "updates_ready":
			case "updates_check":
			case "updates_abort":
				return NO_UPDATES;
			case "refresh_thread_staleness":
			case "refresh_thread_ref_staleness":
				return 0;
			case "get_commit_graph":
				return { commits: [], max_columns: 0, revision: 1, checked: true };
			case "get_commit_stats":
				return {};
			case "get_wip_diff_stats":
				return { files_changed: 0, insertions: 0, deletions: 0 };
			case "list_refs":
				return { local: [], remote: [], tags: [], stashes: [] };
			case "list_stashes":
			case "list_reviews":
			case "list_threads":
			case "list_session_commits":
			case "resolve_threads":
			case "diff_unstaged":
				return [];
			case "get_active_review":
				return null;
			case "get_review_snapshots":
				return { working_tree_snapshot: null, index_snapshot: null };
			case "line_credits":
				return creditsReply(args, null);
			case "get_status":
				return { unstaged: [], staged: [], conflicted: [] };
			case "get_dirty_counts":
				return { staged: 0, unstaged: 0, conflicted: 0 };
			case "get_operation_state":
				return {
					op_type: "None",
					source_branch: null,
					target_branch: null,
					onto_oid: null,
					progress: null,
					rebase_message: null,
					commit: null,
				};
			default:
				this.unanswered.add(cmd);
				throw {
					code: "unknown_error",
					message: `No answer is seeded for ${cmd}`,
				} satisfies TrunkError;
		}
	}
}
