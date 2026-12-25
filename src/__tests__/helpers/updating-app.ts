import { fireEvent, screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import type { UpdatePhase, UpdateStatus } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import type { TabInfo } from "../../lib/tabs/tab-types.js";
import { makeFile, makeMergeSides } from "./factories.js";
import type { HeldReply } from "./next-replies.js";
import { NO_UPDATES } from "./no-updates.js";
import { press } from "./press-button.js";
import { StartupHarness } from "./startup-harness.js";
import { anUpdatePermit } from "./update-permit.js";
import { writeIn } from "./write-in.js";

const ACTIVE: TabInfo = {
	id: "active",
	repoPath: "/active",
	repoName: "active",
};
const OTHER: TabInfo = {
	id: "other",
	repoPath: "/other",
	repoName: "other",
};

export const DISK_FULL: TrunkError = { code: "io_error", message: "Disk full" };

/** What a copy that installs its own updates reports of version 2.0.0. */
export function updateIn(
	phase: UpdatePhase,
	rest: Partial<UpdateStatus> = {},
): UpdateStatus {
	return {
		...NO_UPDATES,
		phase,
		version: "2.0.0",
		eligible: true,
		adopted: true,
		...rest,
	};
}

/** The app over a backend that reports on updates, until the test ends. */
export class UpdatingApp extends StartupHarness {
	static withoutRepository(): UpdatingApp {
		return new UpdatingApp([]);
	}

	/** The repository active, on screen. */
	static withOneRepository(): UpdatingApp {
		return new UpdatingApp([ACTIVE]);
	}

	/** The repositories active and other, with active on screen. */
	static withTwoRepositories(): UpdatingApp {
		return new UpdatingApp([ACTIVE, OTHER]);
	}

	private constructor(tabs: readonly TabInfo[]) {
		super(tabs, ACTIVE.id);
		this.reports(NO_UPDATES);
		this.host.accepts("updates_install");
		onTestFinished(() => this.teardown());
	}

	/** Has the backend start with `status` and keep it once startup is verified. */
	reports(status: UpdateStatus): void {
		this.host.seedResponse("updates_status", status);
		this.host.seedResponse("updates_ready", status);
	}

	/** Has the backend hold a downloaded version 2.0.0, which a restart installs
	 *  under `permit`. */
	hasDownloaded(permit = "permit"): void {
		const ready = updateIn("ready");
		this.reports(ready);
		this.host.seedResponse("updates_abort", ready);
		this.host.seedResponse("updates_prepare", anUpdatePermit(permit));
	}

	/** Tells the window the backend's update state changed to `status`. */
	async announce(status: UpdateStatus): Promise<void> {
		await this.host.emit("updates-changed", status);
		await this.settle();
	}

	/** Picks Check for Updates in the native menu. */
	async checkFromMenu(): Promise<void> {
		await this.host.emit("updates-open", null);
		await this.settle();
	}

	/** Lets the first check Trunk makes by itself come due. */
	async untilFirstCheck(): Promise<void> {
		this.clock.advanceBy(15_000);
		await this.settle();
	}

	panel(): HTMLElement {
		return screen.getByRole("region", { name: "Trunk updates" });
	}

	/** The update panel, or null while it is closed. */
	openPanel(): HTMLElement | null {
		return screen.queryByRole("region", { name: "Trunk updates" });
	}

	/** Presses outside the update panel, which closes it. */
	async dismissPanel(): Promise<void> {
		await fireEvent.pointerDown(document.body);
		if (this.openPanel()) throw new Error("the update panel stayed open");
	}

	async confirmRestart(): Promise<void> {
		await press("Restart to update to 2.0.0");
		await press("Restart and install 2.0.0");
	}

	/** Restarts into the update while Trunk is still counting the changes of a
	 *  repository, and leaves that count running. */
	async restartDuringRefresh(): Promise<HeldReply<"get_dirty_counts">> {
		const refresh = this.host.holdNextReply("get_dirty_counts");
		await this.host.emitRepoChanged({ repo: "/active", paths: ["file.txt"] });
		this.clock.advanceBy(REPO_CHANGE_DELAY_MS);
		await refresh.entered;
		await this.confirmRestart();

		return refresh;
	}

	/** Closes the tab `name` while the disk takes no writes, so the tabs saved
	 *  still hold it. */
	async closeUnsaved(name: string): Promise<void> {
		this.host.refusesNext("prefs_set_tabs", DISK_FULL);
		await this.close(name);
		await screen.findByText("Could not save tabs: Disk full");
	}

	/** Starts over a conflict in `path`, writes `resolution` in its merge editor,
	 *  and closes the editor with the conflict still open. */
	async leaveUnfinishedMerge(path: string, resolution: string): Promise<void> {
		this.host.seedResponse("get_status", {
			unstaged: [],
			staged: [],
			conflicted: [makeFile(path, "Conflicted")],
		});
		this.host.seedResponse("get_merge_sides", makeMergeSides());
		await this.launch();
		await fireEvent.click(await screen.findByText(path));
		await screen.findByRole("textbox", { name: "Merge output" });
		await writeIn("Merge output", resolution);
		await press("Close merge editor");
	}
}
