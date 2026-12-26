import type { AppDriver } from "../drivers/index.js";
import { setup } from "../harness/index.js";
import { ONE_EDIT } from "./one-edit.js";

export async function showingItsWorkingTreeOnDelta(): Promise<AppDriver> {
	const app = await setup({ repo: ONE_EDIT, otherMachines: true });
	await app.openOnDelta("First");
	await app.staging.open();
	await app.elapseUntil("the edit on delta", () =>
		app.staging.unstagedFiles().length > 0 ? true : null,
	);

	return app;
}

export function showsBothFiles(app: AppDriver): string[] | null {
	const files = app.staging.unstagedFiles();

	return files.length > 1 ? files : null;
}
