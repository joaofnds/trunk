import { waitFor } from "../harness/wait.js";
import { MADE_ELSEWHERE } from "./commit-elsewhere.js";
import type { AppDriver } from "./index.js";

export async function viewListenerRequested(app: AppDriver): Promise<void> {
	await waitFor("the view's repo-changed listener", () =>
		app
			.invokes()
			.some(
				({ cmd, args }) =>
					cmd === "plugin:event|listen" && args.event === "repo-changed",
			)
			? true
			: null,
	);
}

export function showsCommitMadeElsewhere(app: AppDriver): true | null {
	return app.repo.commitRows().includes(MADE_ELSEWHERE) ? true : null;
}
