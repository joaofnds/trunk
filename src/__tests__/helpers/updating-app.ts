import { fireEvent, screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import type { UpdatePhase, UpdateStatus } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import type { TabInfo } from "../../lib/tabs/tab-info.js";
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

export function updateIn(
	phase: UpdatePhase,
	rest: Partial<UpdateStatus> = {},
): UpdateStatus {
	return {
		...NO_UPDATES,
		phase,
		version: "2.0.0",
		eligible: true,
		...rest,
	};
}

export class UpdatingApp extends StartupHarness {
	static withoutRepository(): UpdatingApp {
		return new UpdatingApp([]);
	}

	static withOneRepository(): UpdatingApp {
		return new UpdatingApp([ACTIVE]);
	}

	static withTwoRepositories(): UpdatingApp {
		return new UpdatingApp([ACTIVE, OTHER]);
	}

	private constructor(tabs: readonly TabInfo[]) {
		super(tabs, ACTIVE.id);
		this.reports(NO_UPDATES);
		this.host.accepts("updates_install");
		onTestFinished(() => this.teardown());
	}

	reports(status: UpdateStatus): void {
		this.host.seedResponse("updates_status", status);
		this.host.seedResponse("updates_ready", status);
	}

	hasDownloaded(permit = "permit"): void {
		const ready = updateIn("ready");
		this.reports(ready);
		this.host.seedResponse("updates_abort", ready);
		this.host.seedResponse("updates_prepare", anUpdatePermit(permit));
	}

	async announce(status: UpdateStatus): Promise<void> {
		await this.host.emit("updates-changed", status);
		await this.settle();
	}

	async checkFromMenu(): Promise<void> {
		await this.host.emit("updates-open", null);
		await this.settle();
	}

	async untilFirstCheck(): Promise<void> {
		this.clock.advanceBy(15_000);
		await this.settle();
	}

	panel(): HTMLElement {
		return screen.getByRole("region", { name: "Trunk updates" });
	}

	openPanel(): HTMLElement | null {
		return screen.queryByRole("region", { name: "Trunk updates" });
	}

	async dismissPanel(): Promise<void> {
		await fireEvent.pointerDown(document.body);
		if (this.openPanel()) throw new Error("the update panel stayed open");
	}

	async confirmRestart(): Promise<void> {
		await press("Restart to update to 2.0.0");
		await press("Restart and install 2.0.0");
	}

	async callRestartOff(): Promise<void> {
		const drain = this.host.holdNextReply("updates_drained");
		await this.confirmRestart();
		await this.untilRestartBegins();
		await drain.entered;
		await this.announce(updateIn("preparing"));
		await press("Cancel restart");
		drain.reject({
			code: "update_preparing",
			message: "Preparation was aborted.",
		});
		await this.settle();
	}

	async restartDuringRefresh(): Promise<HeldReply<"get_status">> {
		const refresh = this.host.holdNextReply("get_status");
		await this.host.emitRepoChanged({ repo: "/active", paths: ["file.txt"] });
		this.clock.advanceBy(REPO_CHANGE_DELAY_MS);
		await refresh.entered;
		await this.confirmRestart();

		return refresh;
	}

	async closeUnsaved(name: string): Promise<void> {
		this.host.refusesNext("prefs_set_tabs", DISK_FULL);
		await this.close(name);
		await screen.findByText("Could not save tabs: Disk full");
	}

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
