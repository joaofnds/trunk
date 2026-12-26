import { waitFor } from "@testing-library/svelte";
import { expect } from "vitest";
import { REPO_CHANGE_DELAY_MS } from "../../../lib/coalesced-task.js";
import type { RepoViewHost } from "../repo-view-host.js";
import { toastsShown } from "../shown-toasts.js";

export const LOCKED = { code: "store", message: "database is locked" } as const;

export async function changeLockedReviews(
	host: RepoViewHost,
	view: Awaited<ReturnType<typeof host.openRepository>>,
): Promise<void> {
	await host.emit("reviews-changed", "/repo");
	view.scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
	await waitFor(() =>
		expect(toastsShown()).toContainEqual({
			message: expect.stringContaining(LOCKED.message),
			kind: "error",
		}),
	);
}
