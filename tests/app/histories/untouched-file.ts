import type { AppDriver } from "../drivers/index.js";

export async function openTheUntouchedFile(app: AppDriver) {
	await app.repo.open();
	await app.review.openPanel();
	await app.openTrackedFile("untouched");
}
