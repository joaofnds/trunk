import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { TrunkError } from "../../lib/invoke.js";
import type { HeldReply } from "./next-replies.js";
import { repliesShown } from "./replies-shown.js";
import {
	clickCommit,
	detailFor,
	listed,
	RepoViewHost,
} from "./repo-view-host.js";

interface Selection {
	readonly row: string | null;
	readonly details: string | null;
}

class PendingCommit {
	constructor(
		private readonly oid: string,
		private readonly read: HeldReply<"get_commit_detail">,
	) {}

	async arrives(): Promise<void> {
		this.read.release(detailFor(this.oid));
		await repliesShown();
	}

	async fails(error: TrunkError): Promise<void> {
		this.read.reject(error);
		await repliesShown();
	}
}

export class RepoViewSelection extends RepoViewHost {
	private scheduler = new FakeScheduler();

	static override untilTestEnds(): RepoViewSelection {
		const host = new RepoViewSelection();
		host.install();
		onTestFinished(() => host.dispose());

		return host;
	}

	override async openRepository(
		options?: Parameters<RepoViewHost["openRepository"]>[0],
	) {
		const view = await super.openRepository(options);
		this.scheduler = view.scheduler;

		return view;
	}

	async openOn(
		oid: string,
		options?: Parameters<RepoViewHost["openRepository"]>[0],
	) {
		const view = await this.openRepository(options);
		await this.show(oid);

		return view;
	}

	async show(oid: string): Promise<void> {
		await this.selectCommit(oid);
		await screen.findByText(`${oid}.txt`);
	}

	pressPending(oid: string): Promise<PendingCommit> {
		return this.pending(oid, () => clickCommit(oid));
	}

	stepPending(oid: string, key = "j"): Promise<PendingCommit> {
		return this.pending(oid, () => pressKey(key));
	}

	async pending(
		oid: string,
		act: () => Promise<unknown>,
	): Promise<PendingCommit> {
		const read = this.holdNextReply(
			"get_commit_detail",
			(args) => args.oid === oid,
		);
		this.seedCommit(oid);
		await act();
		await read.entered;

		return new PendingCommit(oid, read);
	}

	async passes(ms: number): Promise<void> {
		this.scheduler.advanceBy(ms);
		await tick();
	}

	seedUncommittedChanges(): void {
		this.seedStatus({ staged: [listed("changed")] });
	}

	async pressUncommittedChanges(): Promise<void> {
		const message = await screen.findByText("// WIP");
		const row = message.closest('[data-testid="commit-row"]');
		if (!row) throw new Error("the uncommitted changes have no row");

		await fireEvent.click(row);
		await repliesShown();
	}

	get selection(): Selection {
		const row = screen
			.queryAllByTestId("commit-row")
			.find((shown) => shown.getAttribute("aria-selected") === "true");

		return {
			row: row ? commitNamedIn(row) : null,
			details: commitNamedIn(screen.queryByTestId("commit-detail")),
		};
	}
}

export async function pressKey(key: string): Promise<void> {
	await fireEvent.keyDown(window, { key });
}

export async function closeDetails(): Promise<void> {
	await fireEvent.click(
		screen.getByRole("button", { name: "Close commit detail" }),
	);
	await repliesShown();
}

function commitNamedIn(shown: HTMLElement | null): string | null {
	const text = shown?.textContent ?? "";
	if (text.includes("// WIP")) return "uncommitted";

	return text.match(/(\w+) change/)?.[1] ?? null;
}
