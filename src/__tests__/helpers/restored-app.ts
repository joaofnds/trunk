import { cleanup, fireEvent, screen, within } from "@testing-library/svelte";
import { onTestFinished, vi } from "vitest";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import { setPageFonts } from "../../lib/page-fonts.svelte.js";
import type { PersistedTab } from "../../lib/tab-types.js";
import { _resetToasts } from "../../lib/toast.svelte.js";
import { OneFileCommits, openDiffOf } from "./one-file-commits.js";
import { repliesShown } from "./replies-shown.js";
import type { HeldReply } from "./repository-read-host.js";
import { StartupHarness } from "./startup-harness.js";
import { StoredReviews } from "./stored-reviews.js";

export const REPO_A = "/repo/A";
export const REPO_B = "/repo/B";

const TAB_A: PersistedTab = { id: "tab-a", repoPath: REPO_A, repoName: "A" };
const TAB_B: PersistedTab = { id: "tab-b", repoPath: REPO_B, repoName: "B" };

/** The app opening the repository tabs a last launch left, over what the test
 *  stores in each repository, until the test ends. */
export class RestoredApp extends StartupHarness {
	readonly reviews = new StoredReviews(this.host);
	readonly commits = new OneFileCommits(this.host);

	/** Tab A alone, active. */
	static withOneTab(): RestoredApp {
		return new RestoredApp([TAB_A]);
	}

	/** Tabs A and B, A active. */
	static withTwoTabs(): RestoredApp {
		return new RestoredApp([TAB_A, TAB_B]);
	}

	private constructor(tabs: PersistedTab[]) {
		super(tabs, tabs[0].id);
		_resetToasts();
		setPageFonts({});
		onTestFinished(() => {
			this.teardown();
			setPageFonts({});
			_resetToasts();
		});
	}

	savedPreference(key: string): unknown {
		return this.host.preferences.get(key);
	}

	savePreferences(preferences: Readonly<Record<string, unknown>>): void {
		for (const [key, value] of Object.entries(preferences))
			this.host.preferences.set(key, value);
	}

	/** Leaves the read of the preference `key` running until the test settles it. */
	holdPreferenceRead(key: string): HeldReply {
		return this.host.holdNextReply("prefs_get", (args) => args.key === key);
	}

	refusePreferenceRead(key: string): void {
		this.host.answers("prefs_get", (args) => {
			if (args.key === key) throw refusal(`could not read ${key}`);

			return this.savedPreference(String(args.key)) ?? null;
		});
	}

	refusePreferenceWrite(key: string): void {
		this.host.answers("prefs_set", (args) => {
			if (args.key === key) throw refusal(`could not write ${key}`);

			this.host.preferences.set(String(args.key), args.value);

			return null;
		});
	}

	/** Closes the app and starts it again over what it saved. */
	async relaunch(): Promise<void> {
		cleanup();
		this.start();
		await repliesShown();
	}

	/** Shows the repository in the tab `name`, as pressing the tab does. */
	async showTab(name: string): Promise<void> {
		await this.activate(name);
		await repliesShown();
	}

	/** Enters review, and waits for the active review to show. */
	async enterReviewOfCommits(): Promise<void> {
		await pressReviewButton();
		await vi.dynamicImportSettled();
		await screen.findByRole("button", { name: /^Jump to commit/ });
	}

	async leaveReview(): Promise<void> {
		await pressReviewButton();
		await repliesShown();
	}

	/** Makes the review `id` the active one from the reviews list, and waits out
	 *  the pause between two reads of the store. */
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

	/** Narrows the review to the threads `preset` keeps. */
	async pickPreset(preset: string): Promise<void> {
		await fireEvent.click(await presetButton(preset));
		await repliesShown();
	}
}

/** Starts `app` over a commit in each of its two repositories, and opens each
 *  commit's diff in its own tab, B's on screen. */
export async function openADiffInEachTab(app: RestoredApp): Promise<void> {
	app.commits.seed(REPO_A, "commit-a", "a.ts");
	app.commits.seed(REPO_B, "commit-b", "b.ts");
	app.start();
	await openDiffOf("a.ts");
	await app.showTab("B");
	await openDiffOf("b.ts");
}

/** Presses `key` with Command held. */
export async function pressCommandWith(key: string): Promise<void> {
	await fireEvent.keyDown(window, { key, metaKey: true });
}

/** The count the Review button shows, or null for no badge. */
export function reviewCount(): number | null {
	const badge = reviewButton().querySelector(".toolbar-badge");

	return badge ? Number(badge.textContent) : null;
}

/** The shown review's button for the threads `preset` keeps. */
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
