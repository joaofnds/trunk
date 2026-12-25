import { cleanup, fireEvent, screen, within } from "@testing-library/svelte";
import { onTestFinished, vi } from "vitest";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import { setPageFonts } from "../../lib/settings/page-fonts.svelte.js";
import type { TabInfo } from "../../lib/tabs/tab-types.js";
import type { HeldReply } from "./next-replies.js";
import { OneFileCommits, openDiffOf } from "./one-file-commits.js";
import { repliesShown } from "./replies-shown.js";
import { StartupHarness } from "./startup-harness.js";
import { StoredReviews } from "./stored-reviews.js";

export const REPO_A = "/repo/A";
export const REPO_B = "/repo/B";

const TAB_A: TabInfo = { id: "tab-a", repoPath: REPO_A, repoName: "A" };
const TAB_B: TabInfo = { id: "tab-b", repoPath: REPO_B, repoName: "B" };

export class RestoredApp extends StartupHarness {
	readonly reviews = new StoredReviews(this.host);
	readonly commits = new OneFileCommits(this.host);

	static withOneTab(): RestoredApp {
		return new RestoredApp([TAB_A]);
	}

	static withTwoTabs(): RestoredApp {
		return new RestoredApp([TAB_A, TAB_B]);
	}

	private constructor(tabs: readonly TabInfo[]) {
		super(tabs, tabs[0].id);
		setPageFonts({});
		onTestFinished(() => {
			this.teardown();
			setPageFonts({});
		});
	}

	savePreferences(preferences: Readonly<Record<string, unknown>>): void {
		for (const [key, value] of Object.entries(preferences)) {
			this.host.preferences.set(key, value);
		}
	}

	holdPreferenceRead(key: string): HeldReply<"prefs_get"> {
		return this.host.holdNextReply("prefs_get", (args) => args.key === key);
	}

	refusePreferenceRead(key: string): void {
		this.host.answers("prefs_get", (args) => {
			if (args.key === key) throw refusal(`could not read ${key}`);

			return this.savedPreference(args.key) ?? null;
		});
	}

	refusePreferenceWrite(key: string): void {
		this.host.answers("prefs_set", (args) => {
			if (args.key === key) throw refusal(`could not write ${key}`);

			this.host.preferences.set(args.key, args.value);
		});
	}

	async relaunch(): Promise<void> {
		cleanup();
		this.start();
		await repliesShown();
	}

	async showTab(name: string): Promise<void> {
		await this.activate(name);
		await repliesShown();
	}

	async enterReviewOfCommits(): Promise<void> {
		await pressReviewButton();
		await vi.dynamicImportSettled();
		await screen.findByRole("button", { name: /^Jump to commit/ });
	}

	async leaveReview(): Promise<void> {
		await pressReviewButton();
		await repliesShown();
	}

	async activateReview(id: string): Promise<void> {
		await fireEvent.click(
			await screen.findByRole("button", { name: `Active review ${id}` }),
		);
		await repliesShown();
		this.clock.advanceBy(REPO_CHANGE_DELAY_MS);
		await repliesShown();
	}

	async hideReviewThreads(): Promise<void> {
		await fireEvent.click(
			await screen.findByRole("button", { name: "Hide review threads" }),
		);
		await repliesShown();
	}

	async pickPreset(preset: string): Promise<void> {
		await fireEvent.click(await presetButton(preset));
		await repliesShown();
	}
}

export async function openADiffInEachTab(app: RestoredApp): Promise<void> {
	app.commits.seed(REPO_A, "commit-a", "a.ts");
	app.commits.seed(REPO_B, "commit-b", "b.ts");
	app.start();
	await openDiffOf("a.ts");
	await app.showTab("B");
	await openDiffOf("b.ts");
}

export async function pressCommandWith(key: string): Promise<void> {
	await fireEvent.keyDown(window, { key, metaKey: true });
}

export function reviewCount(): number | null {
	const badge = reviewButton().querySelector(".toolbar-badge");

	return badge ? Number(badge.textContent) : null;
}

export async function presetButton(preset: string): Promise<HTMLElement> {
	const panel = await screen.findByLabelText("Review threads", {
		selector: "section",
	});

	return within(panel).findByRole("button", { name: new RegExp(`^${preset}`) });
}

function reviewButton(): HTMLElement {
	return screen.getByLabelText("Review", { selector: "button" });
}

async function pressReviewButton(): Promise<void> {
	await screen.findByLabelText("Review", { selector: "button" });
	await fireEvent.click(reviewButton());
}

function refusal(message: string) {
	return { code: "unknown_error", message };
}
