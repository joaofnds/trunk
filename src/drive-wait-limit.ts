import { realScheduler, type Scheduler } from "./lib/scheduler.js";

/** How long a wait of the drive route watches the page before it gives up. */
export interface WaitLimit {
	readonly scheduler: Scheduler;
	readonly deadlineMs: number;
}

/**
 * It runs out before the server stops waiting (PAGE_DEADLINE in
 * src-tauri/src/drive/page.rs, 25s), so the caller reads what the page waited
 * for rather than the server's bare timeout.
 */
export const PAGE_WAIT: WaitLimit = {
	scheduler: realScheduler,
	deadlineMs: 20_000,
};
