import { SvelteMap } from "svelte/reactivity";
import { failedForNoConnection } from "../machines/no-connection.js";
import type { Scheduler } from "../scheduler.js";
import type { TabInfo } from "./tab-info.js";

export type RepositoryTab = Pick<TabInfo, "id" | "repoPath">;
export type OpenRepositoryTab = RepositoryTab & { readonly repoPath: string };

interface ShownTab extends RepositoryTab {
	/** False while the machine its repository is on is not connected. */
	readonly reachable: boolean;
}

export function repositoryPathKey(path: string): string;
export function repositoryPathKey(path: string | null): string | null;
export function repositoryPathKey(path: string | null): string | null {
	return path?.replace(/\/+$/, "") ?? null;
}

const STEPS = ["waiting", "opening", "open", "visited", "drawn"] as const;
type Step = (typeof STEPS)[number];

class RepositorySession {
	#step = $state<Step>("waiting");
	reachable = $state(true);

	readonly id: string;
	readonly path: string;

	constructor({ id, repoPath }: OpenRepositoryTab) {
		this.id = id;
		this.path = repoPath;
	}

	/** Never goes back, since an open still under way can end after the reader
	 *  has already been to the tab. */
	reach(step: Step): void {
		if (!this.reached(step)) this.#step = step;
	}

	couldNotBeReached(): void {
		this.reachable = false;
		this.#step = "waiting";
	}

	get waitsForItsMachine(): boolean {
		return !this.reachable && !this.reached("opening");
	}

	reached(step: Step): boolean {
		return STEPS.indexOf(this.#step) >= STEPS.indexOf(step);
	}
}

interface RepositoryLifecycle {
	open(path: string): Promise<void>;
	close(path: string): Promise<void>;
	loadUnvisitedBadge(tab: OpenRepositoryTab): Promise<void>;
	unreached(path: string): void;
	failed(tab: OpenRepositoryTab, error: unknown): void;
}

class SharedOpen {
	#waiting = 0;

	constructor(
		readonly path: string,
		readonly ready: Promise<void>,
	) {}

	get wanted(): boolean {
		return this.#waiting > 0;
	}

	join(): void {
		this.#waiting += 1;
	}

	leave(): void {
		this.#waiting -= 1;
	}
}

/** Restore the foreground first; prepare other backends without mounting their views. */
export class RepositoryTabs {
	private readonly sessions = new SvelteMap<string, RepositorySession>();
	private readonly requestedOpens = new Map<string, SharedOpen>();
	private activeId = "";
	private backgroundRunning = false;
	private opening: RepositorySession | undefined;
	private timer: number | undefined;
	private disposed = false;

	constructor(
		private readonly scheduler: Scheduler,
		private readonly lifecycle: RepositoryLifecycle,
	) {}

	restore(tabs: readonly RepositoryTab[]): void {
		for (const tab of tabs) {
			if (tab.repoPath) {
				this.sessions.set(
					tab.id,
					new RepositorySession({ id: tab.id, repoPath: tab.repoPath }),
				);
			}
		}
	}

	/** The welcome screen and picker have already opened this repository. */
	opened(tab: OpenRepositoryTab): void {
		const current = this.sessions.get(tab.id);
		if (current?.path === tab.repoPath) {
			current.reach("open");
			return;
		}

		const session = new RepositorySession(tab);
		session.reach("open");
		this.sessions.set(tab.id, session);
	}

	/** Share a backend until all choices for it have had a chance to attach a tab. */
	async openForTab(
		path: string,
		attach: (openedPath: string) => void,
	): Promise<void> {
		const key = repositoryPathKey(path);
		let opening = this.requestedOpens.get(key);
		if (!opening) {
			opening = new SharedOpen(path, this.lifecycle.open(path));
			this.requestedOpens.set(key, opening);
		}
		opening.join();
		try {
			await opening.ready;
			attach(opening.path);
		} finally {
			opening.leave();
			if (!opening.wanted) {
				this.requestedOpens.delete(key);
				void this.closeUnused(opening.path);
			}
		}
	}

	async closeUnused(path: string): Promise<void> {
		if (this.requestedOpens.get(repositoryPathKey(path))?.path === path) return;

		await this.lifecycle.close(path);
	}

	update(tabs: readonly ShownTab[], activeId: string): void {
		for (const [id, session] of this.sessions) {
			const shown = tabs.find(
				(tab) => tab.id === id && tab.repoPath === session.path,
			);
			if (shown) session.reachable = shown.reachable;
			else this.sessions.delete(id);
		}
		this.activeId = activeId;
		const active = this.sessions.get(activeId);
		if (active) {
			if (active.reached("open")) active.reach("visited");
			void this.prepare(active);
		}
		this.armBackground();
	}

	isReady(tab: RepositoryTab): boolean {
		return this.#hasReached(tab, "open");
	}

	wasVisited(tab: RepositoryTab): boolean {
		return this.#hasReached(tab, "visited");
	}

	waitsForItsMachine(tab: RepositoryTab): boolean {
		const session = this.sessions.get(tab.id);
		return session?.path === tab.repoPath && session.waitsForItsMachine;
	}

	viewReady(tab: RepositoryTab): void {
		if (!this.wasVisited(tab)) return;

		this.sessions.get(tab.id)?.reach("drawn");
		this.armBackground();
	}

	/** Nothing is drawn of a repository whose machine is away, so it keeps none
	 *  behind it waiting. */
	#drawsFirst(): boolean {
		const active = this.sessions.get(this.activeId);

		return active?.reachable === true && !active.reached("drawn");
	}

	#hasReached(tab: RepositoryTab, step: Step): boolean {
		const session = this.sessions.get(tab.id);
		return session?.path === tab.repoPath && session.reached(step);
	}

	dispose(): void {
		this.disposed = true;
		if (this.timer !== undefined) this.scheduler.clearTimeout(this.timer);
	}

	private async prepare(session: RepositorySession): Promise<void> {
		if (
			session.reached("opening") ||
			this.disposed ||
			this.opening ||
			session.waitsForItsMachine
		) {
			return;
		}

		this.opening = session;
		session.reach("opening");
		try {
			await this.openSession(session);
			if (
				!session.reached("open") ||
				this.sessions.get(session.id) !== session
			) {
				return;
			}

			this.releaseOpen(session);
			if (!session.reached("visited")) {
				await this.lifecycle.loadUnvisitedBadge({
					id: session.id,
					repoPath: session.path,
				});
			}
		} finally {
			this.releaseOpen(session);
		}
	}

	private async openSession(session: RepositorySession): Promise<void> {
		const isCurrent = () =>
			!this.disposed && this.sessions.get(session.id) === session;
		try {
			await this.openForTab(session.path, () => {
				if (!isCurrent()) return;

				session.reach(session.id === this.activeId ? "visited" : "open");
			});
		} catch (error) {
			if (!isCurrent()) return;

			if (failedForNoConnection(error)) {
				session.couldNotBeReached();
				this.lifecycle.unreached(session.path);
				return;
			}

			this.sessions.delete(session.id);
			this.lifecycle.failed({ id: session.id, repoPath: session.path }, error);
		}
	}

	private releaseOpen(session: RepositorySession): void {
		if (this.opening !== session) return;

		this.opening = undefined;
		const active = this.sessions.get(this.activeId);
		if (active?.reachable && !active.reached("open")) {
			void this.prepare(active);
		} else {
			this.armBackground();
		}
	}

	private armBackground(): void {
		if (
			this.disposed ||
			this.opening ||
			this.backgroundRunning ||
			this.timer !== undefined
		) {
			return;
		}

		if (this.#drawsFirst() || !this.#nextWaiting()) return;

		// Yield after the foreground render and between repositories.
		this.timer = this.scheduler.setTimeout(() => {
			this.timer = undefined;
			void this.prepareNext();
		}, 0);
	}

	#nextWaiting(): RepositorySession | undefined {
		return Array.from(this.sessions.values()).find(
			(session) => session.reachable && !session.reached("opening"),
		);
	}

	private async prepareNext(): Promise<void> {
		if (this.disposed || this.#drawsFirst()) return;

		const next = this.#nextWaiting();
		if (!next) return;

		this.backgroundRunning = true;
		try {
			await this.prepare(next);
		} finally {
			this.backgroundRunning = false;
			this.armBackground();
		}
	}
}
