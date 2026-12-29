import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { expect } from "vitest";
import type { CommandName } from "../../../lib/invoke.js";
import type { StartupHarness } from "./startup-harness.js";

export async function startThenCloseTab(
	app: StartupHarness,
	command: CommandName,
	button: string,
) {
	const operation = app.host.holdNextReply(command);
	await fireEvent.click(screen.getByRole("button", { name: button }));
	await operation.entered;
	await app.close("repo");
	await waitFor(() => expect(app.host.count("close_repo")).toBe(1));

	return operation;
}

export function pushThenCloseTab(app: StartupHarness) {
	return startThenCloseTab(app, "git_push", "Push");
}

export async function reopenRepository(app: StartupHarness): Promise<void> {
	await app.pickRecent("repo");
	await app.historyShown();
}
