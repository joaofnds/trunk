import { git } from "../harness/git.js";
import type { AppDriver } from "./index.js";

export const MADE_ELSEWHERE = "Made elsewhere";

export function commitElsewhere(app: AppDriver): void {
	git(app.repo.path, ["commit", "--allow-empty", "-m", MADE_ELSEWHERE]);
}
