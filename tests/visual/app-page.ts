import { cpSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import type { Browser, Page } from "playwright";
import type {
	FileLabelStyle,
	UpdateStatus,
} from "../../src/lib/command-replies.js";
import { HostClient, type RepoSpec } from "../app/harness/host-client.js";
import { newPage, VIEWPORT } from "./browser.js";
import "./page/bindings.js";
import { PageRequests } from "./page-requests.js";
import { painted } from "./settle.js";

export const RESTORED_TAB_ID = "visual";

export interface RestoredWindow {
	readonly prefs?: Readonly<Record<string, unknown>>;
	/** Tabs on copies of the repository under the host's home. Each copy's
	 *  relative path is also its tab id. */
	readonly copies?: readonly string[];
	readonly blanks?: readonly string[];
}

interface HeldAnswer {
	readonly command: string;
	readonly released: Promise<void>;
}

/** The host is replaced for every capture: it keeps the prefs the application
 *  writes, and a capture that inherited another's would depend on the order
 *  they ran in. */
export class AppPage {
	private host: HostClient | null = null;
	private held: HeldAnswer | null = null;
	private repository = "";
	private readonly requests: PageRequests;

	private constructor(
		readonly page: Page,
		private readonly url: string,
		private readonly fixtures: string,
	) {
		this.requests = new PageRequests(page);
	}

	static async open(
		browser: Browser,
		url: string,
		fixtures: string,
	): Promise<AppPage> {
		const page = await newPage(browser);
		const appPage = new AppPage(page, url, fixtures);
		await appPage.bind();
		// Puts the app's modules in the page's cache before the first capture.
		// With no host attached, the app stops booting at its first question.
		await page.goto(url);

		return appPage;
	}

	async openRepository(
		repo: string | RepoSpec,
		signal: AbortSignal,
		{ prefs = {}, ...tabs }: RestoredWindow = {},
	): Promise<string> {
		await this.retireHost(signal);
		await this.attachHost();
		const path =
			typeof repo === "string"
				? this.fixture(repo)
				: await this.currentHost().seedRepo(repo);
		await this.storeTab(path, prefs, tabs);
		this.repository = path;

		await this.page.goto(this.url, { signal });
		await this.page
			.locator("[data-testid=commit-row]")
			.first()
			.waitFor({ signal });
		await painted(this.page);

		return path;
	}

	/** Writes a file of the open repository as another program would. */
	editFile(file: string, content: string): Promise<void> {
		writeFileSync(join(this.repository, file), content);
		return this.currentHost().worktreeChange(this.repository, [file]);
	}

	async idle(signal: AbortSignal): Promise<void> {
		await this.page.waitForFunction(() => window.__trunkPending === 0, null, {
			signal,
		});
		await painted(this.page);
	}

	fixture(repository: string): string {
		return join(this.fixtures, repository);
	}

	invoke<T>(command: string, args: Record<string, unknown>): Promise<T> {
		return this.currentHost().invoke<T>(command, args);
	}

	/** Keeps the page waiting for its next answer to the command until the call
	 *  it returns. */
	holdNext(command: string): () => void {
		const gate = Promise.withResolvers<void>();
		this.held = { command, released: gate.promise };

		return gate.resolve;
	}

	emit(
		event: "search-toggle" | "tauri://focus" | "tauri://blur",
	): Promise<void> {
		return this.currentHost().emit(event, null);
	}

	labelFiles(style: FileLabelStyle): Promise<void> {
		return this.currentHost().emit("file-label-style-changed", style);
	}

	announceUpdate(status: UpdateStatus): Promise<void> {
		return this.currentHost().emit("updates-changed", status);
	}

	resize(width: number, height: number): Promise<void> {
		return this.page.setViewportSize({ width, height });
	}

	async resetWindow(): Promise<void> {
		await this.page.emulateMedia({ reducedMotion: null });
		await this.page.setViewportSize(VIEWPORT);
	}

	describeOwed(): string {
		const host = this.host?.describeOutstanding() ?? "no host attached";
		return `${host}\n${this.requests.describe()}`;
	}

	/** Never throws, because it runs on a path that is already failing. */
	describeShown(): Promise<string> {
		return this.page
			.locator("body")
			.ariaSnapshot({ timeout: 2_000 })
			.catch((error: unknown) => `the page would not say: ${error}`);
	}

	async close(): Promise<void> {
		const retired = this.host;
		this.host = null;
		await retired?.shutdown();

		await this.page.close();
	}

	/** A document that asks with no host attached is the one `open` loads to
	 *  cache the app's modules or one being retired, and nothing reads it again.
	 *  Its question goes unanswered, since a rejection would surface in the run's
	 *  output as a fault of the capture. */
	private async bind(): Promise<void> {
		await this.page.exposeFunction(
			"__trunkInvoke",
			(cmd: string, args: Record<string, unknown>) => this.answer(cmd, args),
		);
		await this.page.exposeFunction("__trunkHome", () =>
			this.host === null ? unanswered() : this.host.home,
		);
		await this.page.addInitScript(() => {
			const queued: [string, unknown][] = [];
			let deliver: ((event: string, payload: unknown) => void) | null = null;

			window.__trunkPending = 0;
			window.__trunkOnEvent = (handler) => {
				deliver = handler;
				for (const [event, payload] of queued.splice(0)) {
					handler(event, payload);
				}
			};
			window.__trunkDeliver = (event, payload) => {
				if (deliver) deliver(event, payload);
				else queued.push([event, payload]);
			};
		});
	}

	private async answer(
		command: string,
		args: Record<string, unknown>,
	): Promise<unknown> {
		const held = this.held;
		if (held?.command === command) {
			this.held = null;
			await held.released;
		}

		return this.host === null ? unanswered() : this.host.invoke(command, args);
	}

	/** Takes the page off the application before the host goes, so nothing the
	 *  last capture's document still writes can reach the next capture's host. */
	private async retireHost(signal: AbortSignal): Promise<void> {
		const retired = this.host;
		this.host = null;
		this.held = null;

		try {
			await this.page.goto("about:blank", { signal });
		} finally {
			await retired?.shutdown();
		}
	}

	private async attachHost(): Promise<void> {
		const host = await HostClient.spawn();
		host.onEvent((event, payload) => {
			if (this.host !== host) return;

			void this.page
				.evaluate(([event, payload]) => window.__trunkDeliver(event, payload), [
					event,
					payload,
				] as const)
				.catch((error: unknown) => {
					// Retiring the host navigates away from the document it was delivering to.
					if (this.host === host) throw error;
				});
		});
		this.host = host;
	}

	private async storeTab(
		path: string,
		prefs: Record<string, unknown>,
		{ copies = [], blanks = [] }: Omit<RestoredWindow, "prefs">,
	): Promise<void> {
		const host = this.currentHost();
		const name = basename(path);
		const stored: Record<string, unknown> = {
			open_tabs: [
				{ id: RESTORED_TAB_ID, repoPath: path, repoName: name },
				...copies.map((id) => {
					const repoPath = join(host.home, id);
					cpSync(path, repoPath, { recursive: true });

					return { id, repoPath, repoName: basename(repoPath) };
				}),
				...blanks.map((id) => ({ id, repoPath: null, repoName: "" })),
			],
			active_tab_id: RESTORED_TAB_ID,
			recent_repos: [{ name, path }],
			...prefs,
		};

		for (const [key, value] of Object.entries(stored)) {
			await host.invoke("prefs_set", { key, value });
		}
	}

	private currentHost(): HostClient {
		if (this.host === null) {
			throw new Error("no host: capture a repository first");
		}

		return this.host;
	}
}

function unanswered(): Promise<never> {
	return new Promise(() => {});
}
