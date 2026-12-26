import type { setup } from "../harness/index.js";

export async function openTheUntouchedFile(
	app: Awaited<ReturnType<typeof setup>>,
) {
	await app.repo.open();
	await app.review.openPanel();
	await app.openTrackedFile("untouched");
}
