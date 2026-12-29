import { fireEvent, screen } from "@testing-library/svelte";
import { REPO_CHANGE_DELAY_MS } from "../../../lib/coalesced-task.js";
import type {
	CommandError,
	UpdatePhase,
	UpdateStatus,
} from "../../../lib/command-replies.js";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import { makeFile, makeMergeSides } from "../factories.js";
import type { HeldReply } from "../next-replies.js";
import { NO_UPDATES } from "../no-updates.js";
import { press } from "../press-button.js";
import { repliesShown } from "../replies-shown.js";
import { anUpdatePermit } from "../update-permit.js";
import { writeIn } from "../write-in.js";
import { StartupHarness } from "./startup-harness.js";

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

export const DISK_FULL: CommandError = {
	code: "io_error",
	message: "Disk full",
};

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
		await repliesShown();
	}

	async checkFromMenu(): Promise<void> {
		await this.host.emit("updates-open", null);
		await repliesShown();
	}

	async untilFirstCheck(): Promise<void> {
		this.clock.advanceBy(15_000);
		await repliesShown();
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
		await press("Restart and Install 2.0.0");
	}

	async callRestartOff(): Promise<void> {
		const drain = this.host.holdNextReply("updates_drained");
		await this.confirmRestart();
		await this.untilRestartBegins();
		await drain.entered;

		await this.announce(updateIn("preparing"));
		await press("Cancel Restart");

		drain.reject({
			code: "update_cancelled",
			message: "Preparation was aborted.",
		});
		await repliesShown();
	}

	async restartDuringRefresh(): Promise<HeldReply<"get_status">> {
		const refresh = this.host.holdNextReply("get_status");
		await this.host.emitRepoChanged("/active", {
			kind: "files",
			paths: ["file.txt"],
		});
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
